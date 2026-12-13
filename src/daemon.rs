//! Background service launchers talk to.
//!
//! Owns controllers, virtual devices, layouts.
//! API: JSON-RPC over a local socket.

#[cfg(target_os = "linux")]
mod hold;
mod pads;
mod server;

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::config::ControllerConfig;
use crate::device::{Change, ControllerInfo};
use crate::engine::{Engine, Output, PadSide, input_pressed};
use crate::kind::PadKind;
use crate::layout::Layout;
use crate::mode::{Mode, ModeSwitch};
use crate::output::{VirtualDesktop, VirtualPad, is_virtual};
use crate::pad::PadState;
use crate::rpc::{self, PROTOCOL, Request, RpcError, code};
use crate::schema::{self, SCHEMA_VERSION};
use crate::settings::{DESKTOP_LAYOUT, Settings};
use crate::store::{PASSTHROUGH, Store};
use pads::Pads;
use server::{ConnId, Incoming};

/// Input loop period.
const FRAME: Duration = Duration::from_millis(8);
/// Housekeeping period: pids, settings file.
const HOUSEKEEPING: Duration = Duration::from_secs(1);
/// State events at most this often.
const STATE_PERIOD: Duration = Duration::from_millis(33);

pub use crate::rpc::TOPICS;

/// How to start the daemon.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// None: Store::default_root.
    pub store_root: Option<PathBuf>,
    /// None: rpc::socket_path.
    pub socket: Option<PathBuf>,
    /// Show the tray icon.
    pub tray: bool,
}

/// One client connection.
struct Conn {
    out: Sender<String>,
    topics: BTreeSet<String>,
    /// Holds outputs while binding.
    capture: bool,
}

/// A launcher's running game.
#[derive(Debug, Clone)]
struct Session {
    game: Option<String>,
    /// Explicit layout, beats games.json.
    layout: Option<String>,
    /// Ends when this process exits.
    pid: Option<u32>,
    started: u64,
    /// Found by process scan.
    detected: bool,
}

impl Session {
    fn json(&self, resolved: &str, steam: Value, by_kind: Value) -> Value {
        json!({
            "game": self.game,
            "layout": resolved,
            "steam_layout": steam,
            "steam_layouts": by_kind,
            "pid": self.pid,
            "started": self.started,
            "detected": self.detected,
        })
    }
}

/// Steam layout picked for a game.
struct SteamPick {
    pick: crate::steam_layouts::GamePick,
    config: ControllerConfig,
}

/// Engines for one controller.
struct Slot {
    desktop: Engine,
    gamepad: Option<Engine>,
    /// Inputs held last frame.
    held: BTreeSet<(&'static str, &'static str)>,
    last_state: Option<Instant>,
    /// This controller's own virtual pad.
    pad: Option<VirtualPad>,
    /// Number in the pad's name.
    pad_index: u8,
    kind: PadKind,
}

/// PadKind's JSON name.
fn kind_key(kind: PadKind) -> String {
    json!(kind).as_str().unwrap_or_default().to_string()
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn controller_json(c: &ControllerInfo) -> Value {
    json!({
        "id": c.id,
        "name": c.name,
        "vendor": c.vendor,
        "product": c.product,
        "path": c.path,
        "touchpads": c.touchpads,
        "motion": c.motion,
        "kind": c.kind,
    })
}

fn pad_json(pad: &PadState) -> Value {
    json!({
        "buttons": pad.held(),
        "left_stick": pad.left_stick,
        "right_stick": pad.right_stick,
        "left_trigger": pad.left_trigger,
        "right_trigger": pad.right_trigger,
        "left_pad": pad.left_pad,
        "right_pad": pad.right_pad,
        "motion": pad.motion,
    })
}

/// Union keys, sum motion.
fn merge_desktop(acc: &mut Output, out: &Output) {
    for k in &out.keys {
        if !acc.keys.contains(k) {
            acc.keys.push(k.clone());
        }
    }
    for b in &out.mouse_buttons {
        if !acc.mouse_buttons.contains(b) {
            acc.mouse_buttons.push(b.clone());
        }
    }
    acc.wheel += out.wheel;
    acc.mouse.0 += out.mouse.0;
    acc.mouse.1 += out.mouse.1;
}

fn process_alive(pid: u32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
}

struct Daemon {
    store: Store,
    settings: Settings,
    settings_seen: Option<SystemTime>,
    pads: Pads,
    /// Shared keyboard and mouse.
    desktop: Option<VirtualDesktop>,
    switch: ModeSwitch,
    desktop_id: String,
    desktop_config: ControllerConfig,
    gamepad_id: String,
    gamepad_config: Option<ControllerConfig>,
    /// Steam's layout for this game.
    gamepad_steam: HashMap<PadKind, SteamPick>,
    slots: HashMap<u32, Slot>,
    session: Option<Session>,
    conns: HashMap<ConnId, Conn>,
    probes: Vec<(&'static str, &'static str)>,
    /// Stopped by hand; don't redetect.
    dismissed: Option<u32>,
    #[cfg(feature = "tray")]
    tray: Option<crate::tray::Tray>,
    /// Driver the current pads use.
    pad_output: crate::settings::PadOutput,
    quit: bool,
}

/// Run until quit; blocks.
pub fn run(options: Options) -> Result<(), String> {
    let store = Store::new(options.store_root.unwrap_or_else(Store::default_root));
    let settings = store.settings()?;
    let socket = options.socket.unwrap_or_else(rpc::socket_path);
    let (_socket_file, incoming) = server::listen(&socket)?;
    // Backend changes need a restart.
    let pads = Pads::init(settings.input_backend)?;
    eprintln!("aurelia-input: input backend {:?}", pads.backend());
    let desktop = VirtualDesktop::create()
        .inspect_err(|e| eprintln!("aurelia-input: virtual desktop unavailable: {e}"))
        .ok();
    let pad_output = settings.pad_output;
    let mut daemon = Daemon {
        settings_seen: store.settings_modified(),
        store,
        switch: ModeSwitch::new(settings.start_mode),
        settings,
        pads,
        desktop,
        desktop_id: String::new(),
        desktop_config: ControllerConfig::default(),
        gamepad_id: PASSTHROUGH.into(),
        gamepad_config: None,
        gamepad_steam: HashMap::new(),
        slots: HashMap::new(),
        session: None,
        conns: HashMap::new(),
        probes: schema::input_probes(),
        dismissed: None,
        #[cfg(feature = "tray")]
        tray: None,
        pad_output,
        quit: false,
    };
    #[cfg(feature = "tray")]
    if options.tray {
        match crate::tray::Tray::spawn(daemon.switch.mode()) {
            Ok(tray) => daemon.tray = Some(tray),
            Err(e) => eprintln!("aurelia-input: {e}"),
        }
    }
    #[cfg(not(feature = "tray"))]
    let _ = options.tray;
    daemon.apply_settings();
    daemon.reload_layouts();
    daemon.announce_mode();
    eprintln!("aurelia-input: listening on {}", socket.display());
    daemon.run(incoming);
    Ok(())
}

impl Daemon {
    fn run(&mut self, incoming: Receiver<Incoming>) {
        let mut tick = Instant::now();
        let mut chores = Instant::now();
        while !self.quit {
            for message in incoming.try_iter() {
                self.incoming(message);
            }
            self.tray_requests();
            let now = Instant::now();
            let seconds = now.duration_since(tick).as_secs_f32();
            tick = now;
            self.frame(seconds);
            if now.duration_since(chores) >= HOUSEKEEPING {
                chores = now;
                self.housekeeping();
            }
            std::thread::sleep(FRAME);
        }
        // Let writers flush the last replies.
        self.conns.clear();
        std::thread::sleep(Duration::from_millis(100));
        eprintln!("aurelia-input: quit");
    }

    fn incoming(&mut self, message: Incoming) {
        match message {
            Incoming::Opened { conn, out } => {
                self.conns.insert(
                    conn,
                    Conn {
                        out,
                        topics: BTreeSet::new(),
                        capture: false,
                    },
                );
            }
            Incoming::Closed { conn } => {
                self.conns.remove(&conn);
            }
            Incoming::Call { conn, request } => {
                let reply = self.call(conn, &request);
                let Some(id) = &request.id else { return };
                let line = match reply {
                    Ok(value) => rpc::result(id, &value),
                    Err(e) => rpc::error(id, &e),
                };
                if let Some(c) = self.conns.get(&conn) {
                    let _ = c.out.send(line);
                }
            }
        }
    }

    fn emit(&self, topic: &str, params: Value) {
        let mut line = None;
        for conn in self.conns.values().filter(|c| c.topics.contains(topic)) {
            let text = line.get_or_insert_with(|| rpc::event(topic, params.clone()));
            let _ = conn.out.send(text.clone());
        }
    }

    fn wants(&self, topic: &str) -> bool {
        self.conns.values().any(|c| c.topics.contains(topic))
    }

    fn capturing(&self) -> bool {
        self.conns.values().any(|c| c.capture)
    }

    fn real_ids(&self) -> Vec<u32> {
        self.pads
            .list()
            .filter(|c| !is_virtual(c.vendor, c.product, c.version))
            .map(|c| c.id)
            .collect()
    }

    fn controllers_json(&self) -> Value {
        self.pads
            .list()
            .filter(|c| !is_virtual(c.vendor, c.product, c.version))
            .map(controller_json)
            .collect()
    }

    /// One input frame for every controller.
    fn frame(&mut self, seconds: f32) {
        let mut changed = false;
        for change in self.pads.update() {
            match change {
                Change::Added(c) if is_virtual(c.vendor, c.product, c.version) => {}
                Change::Added(c) => {
                    eprintln!("aurelia-input: + {} ({})", c.name, c.path);
                    let mut slot = self.new_slot(c.kind);
                    let index = self.free_pad_index();
                    slot.pad = self.create_pad(index);
                    slot.pad_index = index;
                    self.slots.insert(c.id, slot);
                    if let Some(b) = self.settings.led_brightness {
                        self.pads.set_led_brightness(c.id, b);
                    }
                    changed = true;
                }
                Change::Removed(id) => {
                    changed |= self.slots.remove(&id).is_some();
                }
            }
        }
        if changed {
            self.emit(
                "controllers",
                json!({ "controllers": self.controllers_json() }),
            );
            self.tray_controllers();
        }
        let capture = self.capturing();
        let mut desktop = Output::default();
        for id in self.real_ids() {
            let Some(raw) = self.pads.state(id) else {
                continue;
            };
            self.input_events(id, &raw);
            let (pad, switched) = self.switch.update(&raw, seconds);
            if let Some(mode) = switched {
                self.mode_changed(mode);
            }
            let mode = self.switch.mode();
            let Some(slot) = self.slots.get_mut(&id) else {
                continue;
            };
            let engine = match mode {
                Mode::Desktop => Some(&mut slot.desktop),
                Mode::Gamepad => slot.gamepad.as_mut(),
            };
            let out = match engine {
                Some(engine) => {
                    engine.set_frame_seconds(seconds);
                    engine.update(&pad);
                    for &h in &engine.output().haptics {
                        self.pads.haptic(id, h);
                    }
                    engine.output().clone()
                }
                None => Output {
                    pad,
                    ..Output::default()
                },
            };
            // Binding UI holds outputs neutral.
            let out = if capture { Output::default() } else { out };
            self.send_pad(id, &out.pad);
            merge_desktop(&mut desktop, &out);
        }
        if let Some(device) = self.desktop.as_mut()
            && let Err(e) = device.send(&desktop)
        {
            eprintln!("aurelia-input: virtual desktop: {e}");
        }
    }

    /// Own pad out, its rumble back.
    fn send_pad(&mut self, id: u32, pad: &PadState) {
        let Some(device) = self.slots.get_mut(&id).and_then(|s| s.pad.as_mut()) else {
            return;
        };
        if let Err(e) = device.send(pad) {
            eprintln!("aurelia-input: virtual pad: {e}");
        }
        if let Ok(Some(r)) = device.poll_rumble() {
            self.pads.rumble(id, r.low, r.high, r.ms);
        }
    }

    /// Input edges and throttled state.
    fn input_events(&mut self, id: u32, raw: &PadState) {
        let wants_input = self.wants("input");
        let wants_state = self.wants("state");
        if !wants_input && !wants_state {
            return;
        }
        let probes = &self.probes;
        let Some(slot) = self.slots.get_mut(&id) else {
            return;
        };
        let mut events = Vec::new();
        if wants_input {
            let held: BTreeSet<_> = probes
                .iter()
                .copied()
                .filter(|(s, i)| input_pressed(raw, s, i))
                .collect();
            for &(source, input) in held.symmetric_difference(&slot.held) {
                let pressed = held.contains(&(source, input));
                events.push((
                    "input",
                    json!({
                        "controller": id,
                        "source": source,
                        "input": input,
                        "alias": schema::input_alias(source, input),
                        "pressed": pressed,
                    }),
                ));
            }
            slot.held = held;
        }
        let due = slot.last_state.is_none_or(|t| t.elapsed() >= STATE_PERIOD);
        if wants_state && due {
            slot.last_state = Some(Instant::now());
            events.push(("state", json!({ "controller": id, "pad": pad_json(raw) })));
        }
        for (topic, params) in events {
            self.emit(topic, params);
        }
    }

    /// Lowest pad number not in use.
    /// Virtual pad via the chosen driver.
    fn create_pad(&self, index: u8) -> Option<VirtualPad> {
        let identity = self.pads.pad_identity(index);
        VirtualPad::create_for(identity, self.settings.pad_output)
            .inspect_err(|e| eprintln!("aurelia-input: virtual pad unavailable: {e}"))
            .ok()
    }

    /// New driver: replug every pad.
    fn replug_pads(&mut self) {
        if self.pad_output == self.settings.pad_output {
            return;
        }
        self.pad_output = self.settings.pad_output;
        eprintln!("aurelia-input: pad output {:?}", self.pad_output);
        let ids: Vec<u32> = self.slots.keys().copied().collect();
        for id in ids {
            // Unplug first: same index.
            let Some(index) = self.slots.get_mut(&id).map(|s| {
                s.pad = None;
                s.pad_index
            }) else {
                continue;
            };
            let pad = self.create_pad(index);
            if let Some(slot) = self.slots.get_mut(&id) {
                slot.pad = pad;
            }
        }
    }

    fn free_pad_index(&self) -> u8 {
        (0..=u8::MAX)
            .find(|i| {
                !self
                    .slots
                    .values()
                    .any(|s| s.pad.is_some() && s.pad_index == *i)
            })
            .unwrap_or(u8::MAX)
    }

    fn new_slot(&self, kind: PadKind) -> Slot {
        let tuned = |config: &ControllerConfig| {
            let mut engine = Engine::new(config.clone());
            engine.set_tuning(self.settings.tuning);
            engine
        };
        Slot {
            desktop: tuned(&self.desktop_config),
            gamepad: match self.gamepad_steam.get(&kind) {
                Some(steam) => Some(tuned(&steam.config)),
                None => self.gamepad_config.as_ref().map(tuned),
            },
            held: BTreeSet::new(),
            last_state: None,
            pad: None,
            pad_index: 0,
            kind,
        }
    }

    /// Session layout, else assigned game.
    fn chosen_gamepad(&self) -> Option<String> {
        let session = self.session.as_ref()?;
        session.layout.clone().or_else(|| {
            let game = session.game.as_ref()?;
            self.store.games().unwrap_or_default().remove(game)
        })
    }

    /// Session, games, Steam, then settings.
    fn resolve_gamepad(&self) -> String {
        let wanted = self
            .chosen_gamepad()
            .or_else(|| self.settings.gamepad_layout.clone())
            .unwrap_or_else(|| PASSTHROUGH.into());
        if self.store.exists(&wanted) {
            wanted
        } else {
            eprintln!("aurelia-input: layout {wanted} missing, passthrough");
            PASSTHROUGH.into()
        }
    }

    /// Steam's layouts for the running game.
    fn steam_picks(&self) -> HashMap<PadKind, SteamPick> {
        let game = self.session.as_ref().and_then(|s| s.game.as_ref());
        let app = game
            .and_then(|g| g.strip_prefix(crate::process::STEAM_PREFIX))
            .and_then(|a| a.parse().ok());
        let (Some(game), Some(app)) = (game, app) else {
            return HashMap::new();
        };
        if !self.settings.steam_game_layouts || self.chosen_gamepad().is_some() {
            return HashMap::new();
        }
        PadKind::ALL
            .into_iter()
            .chain([PadKind::Other])
            .filter_map(|kind| Some((kind, Self::steam_pick(game, app, kind)?)))
            .collect()
    }

    /// One controller type's Steam layout.
    fn steam_pick(game: &str, app: u32, kind: PadKind) -> Option<SteamPick> {
        let pick = crate::steam_layouts::for_app(app, kind)?;
        let loaded = std::fs::read_to_string(&pick.layout.path)
            .map_err(|e| e.to_string())
            .and_then(|t| ControllerConfig::parse(&t).map_err(|e| e.to_string()))
            .and_then(|c| Layout::from_config(&c, None));
        match loaded {
            Ok(imported) => {
                eprintln!(
                    "aurelia-input: {game}, {}: {} ({})",
                    kind.label(),
                    pick.layout.title,
                    pick.reason
                );
                Some(SteamPick {
                    config: imported.layout.to_config(),
                    pick,
                })
            }
            Err(e) => {
                eprintln!(
                    "aurelia-input: {game}, {}: Steam layout unusable: {e}",
                    kind.label()
                );
                None
            }
        }
    }

    /// First controller's type, else Triton.
    fn primary_kind(&self) -> PadKind {
        let first = self.slots.iter().min_by_key(|(id, _)| **id);
        first.map_or(PadKind::SteamController, |(_, s)| s.kind)
    }

    /// Applied Steam layout, for clients.
    fn steam_json(&self) -> Value {
        self.gamepad_steam
            .get(&self.primary_kind())
            .map_or(Value::Null, |s| json!(s.pick))
    }

    /// Steam layouts by controller type.
    fn steam_map_json(&self) -> Value {
        let map: serde_json::Map<String, Value> = self
            .gamepad_steam
            .iter()
            .map(|(kind, s)| (kind_key(*kind), json!(s.pick)))
            .collect();
        Value::Object(map)
    }

    /// Gamepad layout id clients see.
    fn shown_gamepad_id(&self) -> String {
        self.gamepad_steam
            .get(&self.primary_kind())
            .map_or_else(|| self.gamepad_id.clone(), |s| s.pick.layout.id.clone())
    }

    /// Rebuild engines from current layouts.
    fn reload_layouts(&mut self) {
        let desktop = match self.store.layout(&self.settings.desktop_layout) {
            Ok(layout) => (self.settings.desktop_layout.clone(), layout),
            Err(e) => {
                eprintln!("aurelia-input: {e}, using builtin desktop");
                let layout = crate::store::builtin(DESKTOP_LAYOUT).unwrap_or_default();
                (DESKTOP_LAYOUT.to_string(), layout)
            }
        };
        self.desktop_id = desktop.0;
        self.desktop_config = desktop.1.to_config();
        self.gamepad_steam = self.steam_picks();
        self.gamepad_id = self.resolve_gamepad();
        self.gamepad_config = self
            .store
            .layout(&self.gamepad_id)
            .ok()
            .map(|l| l.to_config());
        // Keep pads; swap engines only.
        let slots: Vec<(u32, PadKind)> = self.slots.iter().map(|(id, s)| (*id, s.kind)).collect();
        for (id, kind) in slots {
            let fresh = self.new_slot(kind);
            if let Some(slot) = self.slots.get_mut(&id) {
                slot.desktop = fresh.desktop;
                slot.gamepad = fresh.gamepad;
            }
        }
        self.tray_detail();
    }

    fn apply_settings(&mut self) {
        let s = &self.settings;
        self.switch.set_hold_seconds(s.mode_hold_seconds);
        self.pads.set_chime(s.chime);
        self.pads.set_click_micros(s.click_pulse_micros);
        let tick = s.trackpad_tick_gain_db;
        self.pads.set_tick_gain(tick.left, tick.right);
        if let Some(b) = s.led_brightness {
            for id in self.real_ids() {
                self.pads.set_led_brightness(id, b);
            }
        }
        #[cfg(feature = "tray")]
        if let Some(tray) = self.tray.as_mut() {
            tray.set_popup(s.popup);
        }
        for slot in self.slots.values_mut() {
            slot.desktop.set_tuning(s.tuning);
            if let Some(g) = slot.gamepad.as_mut() {
                g.set_tuning(s.tuning);
            }
        }
        self.replug_pads();
    }

    fn set_settings(&mut self, next: Settings) -> Result<(), RpcError> {
        self.store.save_settings(&next).map_err(RpcError::failed)?;
        self.settings_seen = self.store.settings_modified();
        self.settings = next;
        self.apply_settings();
        self.reload_layouts();
        self.emit("settings", json!({ "settings": self.settings }));
        Ok(())
    }

    fn mode_changed(&mut self, mode: Mode) {
        for id in self.real_ids() {
            self.pads.mode_chime(id, mode);
        }
        self.announce_mode();
    }

    fn announce_mode(&mut self) {
        let mode = self.switch.mode();
        #[cfg(feature = "tray")]
        if let Some(tray) = &self.tray {
            tray.set_mode(mode);
        }
        self.emit("mode", json!({ "mode": mode }));
    }

    fn set_mode(&mut self, mode: Mode) {
        if self.switch.mode() != mode {
            self.switch.set_mode(mode);
            self.mode_changed(mode);
        }
    }

    fn session_json(&self) -> Value {
        self.session.as_ref().map_or(Value::Null, |s| {
            s.json(
                &self.shown_gamepad_id(),
                self.steam_json(),
                self.steam_map_json(),
            )
        })
    }

    fn end_session(&mut self, reason: &str) {
        if self.session.take().is_some() {
            self.reload_layouts();
            self.emit("session", json!({ "session": null, "reason": reason }));
        }
    }

    fn housekeeping(&mut self) {
        let pid = self.session.as_ref().and_then(|s| s.pid);
        if pid.is_some_and(|p| !process_alive(p)) {
            self.end_session("process exited");
        }
        if self.session.is_none() {
            self.detect_game();
        }
        let seen = self.store.settings_modified();
        if seen != self.settings_seen {
            self.settings_seen = seen;
            match self.store.settings() {
                Ok(s) if s.problems().is_empty() => {
                    self.settings = s;
                    self.apply_settings();
                    self.reload_layouts();
                    self.emit("settings", json!({ "settings": self.settings }));
                }
                Ok(s) => eprintln!(
                    "aurelia-input: settings ignored: {}",
                    s.problems().join("; ")
                ),
                Err(e) => eprintln!("aurelia-input: settings ignored: {e}"),
            }
        }
    }

    /// Start a session for running games.
    fn detect_game(&mut self) {
        let games = self.store.games().unwrap_or_default();
        let running = crate::process::list();
        if self.dismissed.is_some_and(|p| !process_alive(p)) {
            self.dismissed = None;
        }
        // Assigned first, then any Steam.
        let Some((game, pid)) = games
            .keys()
            .find_map(|g| crate::process::find(g, &running).map(|pid| (g.clone(), pid)))
            .or_else(|| crate::process::running_steam_game(&running))
            .filter(|(_, pid)| Some(*pid) != self.dismissed)
        else {
            return;
        };
        eprintln!("aurelia-input: detected {game} (pid {pid})");
        self.session = Some(Session {
            game: Some(game),
            layout: None,
            pid: Some(pid),
            started: now_secs(),
            detected: true,
        });
        self.reload_layouts();
        self.set_mode(Mode::Gamepad);
        let session = self.session_json();
        self.emit(
            "session",
            json!({ "session": session, "reason": "process detected" }),
        );
    }

    #[cfg(feature = "tray")]
    fn tray_requests(&mut self) {
        use crate::tray::Request as TrayRequest;
        let Some(tray) = &self.tray else { return };
        for request in tray.requests() {
            match request {
                TrayRequest::SetMode(mode) => self.set_mode(mode),
                TrayRequest::Quit => self.quit = true,
            }
        }
    }

    #[cfg(not(feature = "tray"))]
    fn tray_requests(&mut self) {}

    fn tray_controllers(&mut self) {
        #[cfg(feature = "tray")]
        {
            let names: Vec<String> = self
                .pads
                .list()
                .filter(|c| !is_virtual(c.vendor, c.product, c.version))
                .map(|c| c.name.clone())
                .collect();
            if let Some(tray) = self.tray.as_mut() {
                tray.set_controllers(names);
            }
        }
    }

    fn tray_detail(&self) {
        #[cfg(feature = "tray")]
        if let Some(tray) = &self.tray {
            let name = match self.gamepad_steam.get(&self.primary_kind()) {
                Some(s) => format!("{} (Steam)", s.pick.layout.title),
                None => self
                    .store
                    .layout(&self.gamepad_id)
                    .map_or_else(|_| "Passthrough".to_string(), |l| l.name),
            };
            let mut line = format!("Gamepad layout: {name}");
            if let Some(game) = self.session.as_ref().and_then(|s| s.game.as_ref()) {
                line += &format!(" ({game})");
            }
            tray.set_detail(Some(line));
        }
    }

    fn status(&self) -> Value {
        json!({
            "mode": self.switch.mode(),
            "desktop_layout": self.desktop_id,
            "gamepad_layout": self.shown_gamepad_id(),
            "steam_layout": self.steam_json(),
            "steam_layouts": self.steam_map_json(),
            "session": self.session_json(),
            "controllers": self.controllers_json(),
            "capture": self.capturing(),
            "virtual_devices": self.desktop.is_some(),
            "virtual_pads": self.slots.values().filter(|s| s.pad.is_some()).count(),
            "pad_output": self.pad_output,
            "input_backend": self.pads.backend(),
            "held_hidraw": self.pads.held(),
            "store": self.store.root(),
            "build": crate::BUILD,
        })
    }

    /// Dispatch one method call.
    fn call(&mut self, conn: ConnId, request: &Request) -> Result<Value, RpcError> {
        let p = &request.params;
        match request.method.as_str() {
            "hello" => Ok(json!({
                "name": "aurelia-input",
                "version": env!("CARGO_PKG_VERSION"),
                "protocol": PROTOCOL,
                "schema": SCHEMA_VERSION,
                "topics": TOPICS,
            })),
            "status" => Ok(self.status()),
            "schema.get" => Ok(json!(schema::schema())),
            "controllers.list" => Ok(self.controllers_json()),
            "layouts.list" => Ok(json!(self.store.layouts())),
            "layouts.get" => {
                let Id { id } = rpc::params(p)?;
                let layout = self.store.layout(&id).map_err(RpcError::not_found)?;
                Ok(json!(layout))
            }
            "layouts.check" => {
                let LayoutParam { layout } = rpc::params(p)?;
                Ok(json!(schema::check(&layout)))
            }
            "layouts.put" => {
                let Put { id, layout } = rpc::params(p)?;
                self.put_layout(&id, &layout)
            }
            "layouts.delete" => {
                let Id { id } = rpc::params(p)?;
                let removed = self.store.delete_layout(&id).map_err(RpcError::params)?;
                if removed {
                    self.reload_layouts();
                    self.emit("layouts", json!({ "id": id, "change": "deleted" }));
                }
                Ok(json!({ "deleted": removed }))
            }
            "layouts.import_steam" => self.import_steam(p),
            "games.list" => Ok(json!(self.store.games().map_err(RpcError::failed)?)),
            "processes.list" => {
                let All { all } = rpc::params(p)?;
                let list = crate::process::distinct(crate::process::list());
                let list: Vec<_> = list
                    .into_iter()
                    .filter(|p| all || p.likely_game || p.steam_app.is_some())
                    .collect();
                Ok(json!(list))
            }
            "presets.list" => Ok(json!(crate::templates::list())),
            "steam.layouts" => Ok(json!(crate::steam_layouts::list())),
            "steam.layout" => self.steam_layout(p),
            "games.set" => {
                let GameSet { game, layout } = rpc::params(p)?;
                self.store
                    .set_game(&game, layout.as_deref())
                    .map_err(RpcError::params)?;
                let current = self.session.as_ref().and_then(|s| s.game.as_ref());
                if current == Some(&game) {
                    self.reload_layouts();
                }
                Ok(json!({ "game": game, "layout": layout }))
            }
            "session.get" => Ok(self.session_json()),
            "session.start" => {
                let start: SessionStart = rpc::params(p)?;
                if let Some(id) = &start.layout
                    && !self.store.exists(id)
                {
                    return Err(RpcError::not_found(format!("no layout {id}")));
                }
                self.session = Some(Session {
                    game: start.game,
                    layout: start.layout,
                    pid: start.pid,
                    started: now_secs(),
                    detected: false,
                });
                self.reload_layouts();
                self.set_mode(start.mode.unwrap_or(Mode::Gamepad));
                let session = self.session_json();
                self.emit("session", json!({ "session": session }));
                Ok(session)
            }
            "session.stop" => {
                let had = self.session.is_some();
                self.dismissed = self
                    .session
                    .as_ref()
                    .filter(|s| s.detected)
                    .and_then(|s| s.pid);
                self.end_session("stopped");
                Ok(json!({ "stopped": had }))
            }
            "mode.get" => Ok(json!({ "mode": self.switch.mode() })),
            "mode.set" => {
                let ModeParam { mode } = rpc::params(p)?;
                self.set_mode(mode);
                Ok(json!({ "mode": mode }))
            }
            "settings.get" => Ok(json!(self.settings)),
            "settings.set" => {
                let next = self.settings.merged(p).map_err(RpcError::params)?;
                self.set_settings(next)?;
                Ok(json!(self.settings))
            }
            "settings.reset" => {
                self.set_settings(Settings::default())?;
                Ok(json!(self.settings))
            }
            "haptics.chime" => {
                let ModeOpt { mode } = rpc::params(p)?;
                let mode = mode.unwrap_or(self.switch.mode());
                let played = self
                    .real_ids()
                    .into_iter()
                    .filter(|&id| self.pads.mode_chime(id, mode))
                    .count();
                Ok(json!({ "played": played }))
            }
            "haptics.pulse" => {
                let Pulse { side, micros } = rpc::params(p)?;
                let side = match side.as_str() {
                    "left" => PadSide::Left,
                    "right" => PadSide::Right,
                    other => return Err(RpcError::params(format!("side {other}"))),
                };
                let played = self
                    .real_ids()
                    .into_iter()
                    .filter(|&id| self.pads.pulse(id, side, micros, 0, 1))
                    .count();
                Ok(json!({ "played": played }))
            }
            "haptics.rumble" => {
                let r: RumbleParams = rpc::params(p)?;
                let ok = |v: f32| (0.0..=1.0).contains(&v);
                if !ok(r.low) || !ok(r.high) || r.ms > 5000 {
                    return Err(RpcError::params("low, high 0..1, ms up to 5000"));
                }
                let played = self
                    .real_ids()
                    .into_iter()
                    .filter(|&id| self.pads.rumble(id, r.low, r.high, r.ms))
                    .count();
                Ok(json!({ "played": played }))
            }
            "haptics.command" | "haptics.script" => {
                let r: RawHaptic = rpc::params(p)?;
                let side = side_byte(&r.side)?;
                let report = if request.method == "haptics.command" {
                    crate::device::command_report(side, r.id, r.gain_db)
                } else {
                    crate::device::script_report(side, r.id, r.gain_db)
                };
                let played = self
                    .real_ids()
                    .into_iter()
                    .filter(|&id| self.pads.send_report(id, &report))
                    .count();
                Ok(json!({ "played": played, "report": hex(&report) }))
            }
            "haptics.tone" => {
                let t: ToneParams = rpc::params(p)?;
                let report = t.report()?;
                let played = self
                    .real_ids()
                    .into_iter()
                    .filter(|&id| {
                        self.pads
                            .play_after_click(id, t.click_micros, t.gap_ms, &report)
                    })
                    .count();
                Ok(json!({ "played": played, "report": hex(&report) }))
            }
            "subscribe" | "unsubscribe" => {
                let Topics { topics } = rpc::params(p)?;
                if let Some(bad) = topics.iter().find(|t| !TOPICS.contains(&t.as_str())) {
                    return Err(RpcError::params(format!("unknown topic {bad}")));
                }
                let conn = self
                    .conns
                    .get_mut(&conn)
                    .ok_or_else(|| RpcError::failed("gone"))?;
                for t in topics {
                    if request.method == "subscribe" {
                        conn.topics.insert(t);
                    } else {
                        conn.topics.remove(&t);
                    }
                }
                Ok(json!({ "topics": conn.topics }))
            }
            "input.capture" => {
                let Enabled { enabled } = rpc::params(p)?;
                let conn = self
                    .conns
                    .get_mut(&conn)
                    .ok_or_else(|| RpcError::failed("gone"))?;
                conn.capture = enabled;
                Ok(json!({ "capture": self.capturing() }))
            }
            "daemon.quit" => {
                self.quit = true;
                Ok(json!({ "quitting": true }))
            }
            other => Err(RpcError::new(
                code::METHOD_NOT_FOUND,
                format!("no method {other}"),
            )),
        }
    }

    fn put_layout(&mut self, id: &str, layout: &Layout) -> Result<Value, RpcError> {
        let check = self
            .store
            .put_layout(id, layout)
            .map_err(RpcError::params)?;
        if !check.is_ok() {
            return Err(RpcError::new(code::INVALID_LAYOUT, "layout does not check")
                .with_data(json!(check)));
        }
        self.reload_layouts();
        self.emit("layouts", json!({ "id": id, "change": "saved" }));
        Ok(json!({ "id": id, "check": check }))
    }

    /// A Steam layout, converted, unsaved.
    fn steam_layout(&self, p: &Value) -> Result<Value, RpcError> {
        #[derive(Deserialize)]
        struct Preview {
            path: String,
            set: Option<String>,
        }
        let Preview { path, set } = rpc::params(p)?;
        let file = std::path::Path::new(&path);
        if !crate::steam_layouts::is_steam_file(file) {
            return Err(RpcError::params(format!("{path}: not a Steam file")));
        }
        let text =
            std::fs::read_to_string(file).map_err(|e| RpcError::params(format!("{path}: {e}")))?;
        let config = ControllerConfig::parse(&text).map_err(|e| RpcError::params(e.to_string()))?;
        let imported = Layout::from_config(&config, set.as_deref()).map_err(RpcError::params)?;
        Ok(json!({ "layout": imported.layout, "warnings": imported.warnings }))
    }

    fn import_steam(&mut self, p: &Value) -> Result<Value, RpcError> {
        let Import {
            id,
            path,
            text,
            set,
            name,
        } = rpc::params(p)?;
        let text = match (text, path) {
            (Some(text), _) => text,
            (None, Some(path)) => std::fs::read_to_string(&path)
                .map_err(|e| RpcError::params(format!("{path}: {e}")))?,
            (None, None) => return Err(RpcError::params("need text or path")),
        };
        let config = ControllerConfig::parse(&text).map_err(|e| RpcError::params(e.to_string()))?;
        let mut imported =
            Layout::from_config(&config, set.as_deref()).map_err(RpcError::params)?;
        if let Some(name) = name {
            imported.layout.name = name;
        }
        if imported.layout.name.trim().is_empty() {
            imported.layout.name = id.clone();
        }
        let mut saved = self.put_layout(&id, &imported.layout)?;
        saved["warnings"] = json!(imported.warnings);
        Ok(saved)
    }
}

#[derive(Deserialize)]
struct Id {
    id: String,
}

#[derive(Deserialize)]
struct LayoutParam {
    layout: Layout,
}

#[derive(Deserialize)]
struct Put {
    id: String,
    layout: Layout,
}

#[derive(Deserialize)]
struct Import {
    id: String,
    path: Option<String>,
    text: Option<String>,
    set: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
struct GameSet {
    game: String,
    layout: Option<String>,
}

#[derive(Deserialize)]
struct SessionStart {
    game: Option<String>,
    layout: Option<String>,
    pid: Option<u32>,
    mode: Option<Mode>,
}

#[derive(Deserialize)]
struct ModeParam {
    mode: Mode,
}

#[derive(Deserialize)]
struct ModeOpt {
    mode: Option<Mode>,
}

#[derive(Deserialize)]
struct Pulse {
    side: String,
    micros: u16,
}

/// Free tone for tuning by ear.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ToneParams {
    hz: u16,
    #[serde(default = "tone_ms")]
    duration_ms: u16,
    #[serde(default = "tone_gain")]
    gain_db: i8,
    #[serde(default)]
    lfo_hz: u16,
    #[serde(default)]
    lfo_depth: u8,
    /// left, right, both, or raw byte.
    #[serde(default = "both")]
    side: Value,
    /// Sweep end; none plays a tone.
    #[serde(default)]
    sweep_to: Option<u16>,
    #[serde(default)]
    click_micros: u16,
    #[serde(default = "tone_gap")]
    gap_ms: u16,
}

fn tone_ms() -> u16 {
    70
}

fn tone_gain() -> i8 {
    -15
}

fn tone_gap() -> u16 {
    50
}

fn both() -> Value {
    json!("both")
}

/// Grip motor test.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RumbleParams {
    #[serde(default)]
    low: f32,
    #[serde(default)]
    high: f32,
    #[serde(default = "rumble_ms")]
    ms: u32,
}

fn rumble_ms() -> u32 {
    300
}

impl ToneParams {
    fn report(&self) -> Result<Vec<u8>, RpcError> {
        let side = side_byte(&self.side)?;
        if !(20..=20000).contains(&self.hz) || self.duration_ms == 0 || self.duration_ms > 5000 {
            return Err(RpcError::params("hz 20..20000, duration_ms 1..5000"));
        }
        let mut report = match self.sweep_to {
            Some(end_hz) => crate::device::sweep_report(crate::device::Sweep {
                side: PadSide::Left,
                gain_db: self.gain_db,
                duration_ms: self.duration_ms,
                start_hz: self.hz,
                end_hz,
            })
            .to_vec(),
            None => crate::device::tone_report(crate::device::Tone {
                gain_db: self.gain_db,
                hz: self.hz,
                duration_ms: self.duration_ms,
                lfo_hz: self.lfo_hz,
                lfo_depth: self.lfo_depth,
            })
            .to_vec(),
        };
        report[1] = side;
        Ok(report)
    }
}

/// left, right, both, or raw byte.
fn side_byte(side: &Value) -> Result<u8, RpcError> {
    match (side, side.as_u64()) {
        (_, Some(raw)) => u8::try_from(raw).map_err(|_| RpcError::params("side byte 0..255")),
        (Value::String(s), _) if s == "left" => Ok(1),
        (Value::String(s), _) if s == "right" => Ok(2),
        (Value::String(s), _) if s == "both" => Ok(3),
        (other, _) => Err(RpcError::params(format!("side {other}"))),
    }
}

/// Command or script by number.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHaptic {
    id: u8,
    #[serde(default = "both")]
    side: Value,
    #[serde(default)]
    gain_db: i8,
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Deserialize)]
struct Topics {
    topics: Vec<String>,
}

#[derive(Deserialize)]
struct All {
    #[serde(default)]
    all: bool,
}

#[derive(Deserialize)]
struct Enabled {
    enabled: bool,
}
