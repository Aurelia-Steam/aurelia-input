//! Print controller input, optionally mapped.
//!
//! Usage: probe [flags] [config.vdf [set]]
//! Flags: --motion --virtual --pulse-test --pulse-scan
//! Also: --desktop desktop.vdf
//! Hold menu one second: switch modes.
//! Feature tray: tray icon, mode popups.

use std::time::{Duration, Instant};

use aurelia_input::device::{Change, Controllers};
use aurelia_input::engine::{CLICK_HAPTIC_INTENSITY, Haptic, PadSide};
use aurelia_input::output::{Rumble, is_virtual};
use aurelia_input::{ControllerConfig, Engine, Mode, ModeSwitch, Output, PadState, Stick, Touch};

/// Print resolution for analog values.
const STEP: f32 = 0.1;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let desktop_path = take_value(&mut args, "--desktop").or_else(default_desktop);
    let show_motion = args.iter().any(|a| a == "--motion");
    let want_virtual = args.iter().any(|a| a == "--virtual");
    let pulse_test = args.iter().any(|a| a == "--pulse-test");
    let pulse_scan = args.iter().any(|a| a == "--pulse-scan");
    args.retain(|a| !a.starts_with("--"));
    let mut devices = want_virtual.then(open_virtual).flatten();
    let mut desktop = desktop_path.map(|path| {
        println!("desktop config: {path}");
        load(&path)
    });
    let mut switch = ModeSwitch::new(Mode::Gamepad);
    let mut mapped = args.first().map(|path| {
        let mut engine = load(path);
        if let Some(set) = args.get(1) {
            let handle = engine.action_set_handle(set).expect("unknown set");
            engine.activate_set(handle);
        }
        engine
    });
    let names = mapped.as_ref().map(action_names).unwrap_or_default();

    let mut pads = Controllers::init().expect("SDL init");
    let mut last: Vec<(u32, String)> = Vec::new();
    let mut last_actions = String::new();
    let mut last_output = String::new();
    let mut tick = Instant::now();
    let mut ui = Ui::start(switch.mode());
    ui.set_mode(switch.mode());
    println!("waiting for controllers, Ctrl+C quits");
    'run: loop {
        let now = Instant::now();
        let seconds = now.duration_since(tick).as_secs_f32();
        tick = now;
        for change in pads.update() {
            match change {
                Change::Added(c) if is_virtual(c.vendor, c.product, c.version) => {
                    println!("  (own virtual pad, id {}, ignored)", c.id);
                }
                Change::Added(c) => {
                    println!(
                        "+ {} {:04x}:{:04x} id {} path {} touchpads {} motion {}",
                        c.name, c.vendor, c.product, c.id, c.path, c.touchpads, c.motion
                    );
                    pads.rumble(c.id, 0.5, 0.5, 200);
                    if pulse_test {
                        run_pulse_test(&pads, c.id);
                    }
                    if pulse_scan {
                        run_pulse_scan(&pads, c.id);
                    }
                }
                Change::Removed(id) => println!("- id {id}"),
            }
        }
        let (ids, pad_names): (Vec<u32>, Vec<String>) = pads
            .list()
            .filter(|c| !is_virtual(c.vendor, c.product, c.version))
            .map(|c| (c.id, c.name.clone()))
            .unzip();
        ui.set_controllers(pad_names);
        for request in ui.requests() {
            match request {
                Menu::SetMode(mode) if mode != switch.mode() => {
                    println!("   mode: {mode:?} (tray)");
                    switch.set_mode(mode);
                    ui.set_mode(mode);
                    for &id in &ids {
                        pads.mode_chime(id, mode);
                    }
                }
                Menu::SetMode(_) => {}
                Menu::Quit => break 'run,
            }
        }
        last.retain(|(id, _)| ids.contains(id));
        for id in ids {
            let Some(raw) = pads.state(id) else { continue };
            let (pad, switched) = switch.update(&raw, seconds);
            if let Some(mode) = switched {
                println!("   mode: {mode:?}");
                pads.mode_chime(id, mode);
                ui.set_mode(mode);
            }
            let active = match switch.mode() {
                Mode::Gamepad => mapped.as_mut(),
                Mode::Desktop => desktop.as_mut(),
            };
            let out = match active {
                Some(engine) => {
                    engine.set_frame_seconds(seconds);
                    engine.update(&pad);
                    for &h in &engine.output().haptics {
                        let played = pads.haptic(id, h);
                        if h.intensity == CLICK_HAPTIC_INTENSITY {
                            println!("   click pulse {:?} played={played}", h.side);
                        }
                    }
                    engine.output().clone()
                }
                // Gamepad without config: passthrough.
                None if switch.mode() == Mode::Gamepad => Output {
                    pad,
                    ..Output::default()
                },
                None => Output::default(),
            };
            let described = describe_output(&out);
            if described != last_output {
                println!("   emulated: {described}");
                last_output = described;
            }
            if let Some(r) = devices.as_mut().and_then(|d| send(d, &out)) {
                println!("   game rumble: {r:?}");
                pads.rumble(id, r.low, r.high, r.ms);
            }
            let line = describe(&pad, &pads.raw_buttons(id), show_motion);
            let seen = last.iter_mut().find(|(i, _)| *i == id);
            if seen.as_ref().is_some_and(|(_, l)| *l == line) {
                continue;
            }
            println!("{id}: {line}");
            match seen {
                Some(slot) => slot.1 = line,
                None => last.push((id, line)),
            }
            if let Some(engine) = mapped.as_ref() {
                let now = fired(engine, &names);
                if now != last_actions {
                    println!("   actions: {now}");
                    last_actions = now;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    println!("quit from tray");
}

/// Tray menu choices.
#[cfg_attr(not(all(feature = "tray", target_os = "linux")), allow(dead_code))]
enum Menu {
    SetMode(Mode),
    Quit,
}

/// Tray icon, if the feature's on.
#[cfg(all(feature = "tray", target_os = "linux"))]
struct Ui(Option<aurelia_input::tray::Tray>);

#[cfg(all(feature = "tray", target_os = "linux"))]
impl Ui {
    fn start(mode: Mode) -> Self {
        match aurelia_input::tray::Tray::spawn(mode) {
            Ok(tray) => {
                println!("tray icon shown");
                Self(Some(tray))
            }
            Err(e) => {
                eprintln!("{e}");
                Self(None)
            }
        }
    }

    fn set_mode(&self, mode: Mode) {
        if let Some(tray) = &self.0 {
            tray.set_mode(mode);
        }
    }

    fn set_controllers(&mut self, names: Vec<String>) {
        if let Some(tray) = &mut self.0 {
            tray.set_controllers(names);
        }
    }

    fn requests(&self) -> Vec<Menu> {
        use aurelia_input::tray::Request;
        let Some(tray) = &self.0 else {
            return Vec::new();
        };
        tray.requests()
            .into_iter()
            .map(|r| match r {
                Request::SetMode(mode) => Menu::SetMode(mode),
                Request::Quit => Menu::Quit,
            })
            .collect()
    }
}

#[cfg(not(all(feature = "tray", target_os = "linux")))]
struct Ui;

#[cfg(not(all(feature = "tray", target_os = "linux")))]
impl Ui {
    fn start(_: Mode) -> Self {
        Self
    }
    fn set_mode(&self, _: Mode) {}
    fn set_controllers(&mut self, _: Vec<String>) {}
    fn requests(&self) -> Vec<Menu> {
        Vec::new()
    }
}

/// Parse a config into an engine.
fn load(path: &str) -> Engine {
    let text = std::fs::read_to_string(path).expect("read config");
    Engine::new(ControllerConfig::parse(&text).expect("parse config"))
}

/// Remove a flag and its value.
fn take_value(args: &mut Vec<String>, flag: &str) -> Option<String> {
    let at = args.iter().position(|a| a == flag)?;
    args.remove(at);
    (at < args.len()).then(|| args.remove(at))
}

/// Valve's Deck desktop layout, if installed.
fn default_desktop() -> Option<String> {
    let home = std::env::var("HOME").ok()?;
    let path = format!("{home}/.local/share/Steam/controller_base/desktop_neptune.vdf");
    std::path::Path::new(&path).exists().then_some(path)
}

#[cfg(all(feature = "uinput", target_os = "linux"))]
struct Virtual {
    pad: aurelia_input::output::VirtualPad,
    desktop: aurelia_input::output::VirtualDesktop,
}
#[cfg(not(all(feature = "uinput", target_os = "linux")))]
type Virtual = ();

#[cfg(all(feature = "uinput", target_os = "linux"))]
fn open_virtual() -> Option<Virtual> {
    use aurelia_input::output::{VirtualDesktop, VirtualPad};
    match VirtualPad::create().and_then(|pad| Ok((pad, VirtualDesktop::create()?))) {
        Ok((pad, desktop)) => {
            println!("virtual pad and desktop created");
            Some(Virtual { pad, desktop })
        }
        Err(e) => {
            eprintln!("virtual devices failed: {e}");
            None
        }
    }
}

#[cfg(not(all(feature = "uinput", target_os = "linux")))]
fn open_virtual() -> Option<Virtual> {
    eprintln!("--virtual needs the uinput feature");
    None
}

/// Send a frame; returns game rumble.
#[cfg(all(feature = "uinput", target_os = "linux"))]
fn send(devices: &mut Virtual, out: &Output) -> Option<Rumble> {
    if let Err(e) = devices.pad.send(&out.pad) {
        eprintln!("virtual pad send: {e}");
    }
    if let Err(e) = devices.desktop.send(out) {
        eprintln!("virtual desktop send: {e}");
    }
    devices.pad.poll_rumble().unwrap_or_else(|e| {
        eprintln!("rumble poll: {e}");
        None
    })
}

#[cfg(not(all(feature = "uinput", target_os = "linux")))]
fn send(_: &mut Virtual, _: &Output) -> Option<Rumble> {
    None
}

/// Buzz left pad, then right.
fn run_pulse_test(pads: &Controllers, id: u32) {
    for side in [PadSide::Left, PadSide::Right] {
        let sent = (0..15)
            .filter(|_| {
                let ok = pads.haptic(id, Haptic { side, intensity: 3 });
                std::thread::sleep(Duration::from_millis(40));
                ok
            })
            .count();
        println!("   pulse test: {side:?} pad, {sent}/15 sent");
        if sent == 0 {
            println!("   SDL: {}", aurelia_input::device::sdl_error());
        }
        std::thread::sleep(Duration::from_millis(700));
    }
}

/// Rising pulse lengths, right pad.
fn run_pulse_scan(pads: &Controllers, id: u32) {
    std::thread::sleep(Duration::from_millis(1500));
    let lengths = [700u16, 2100, 4000, 8000, 16000, 32000, 65535];
    for (n, &on) in lengths.iter().enumerate() {
        let ok = pads.pulse(id, PadSide::Right, on, 0, 1);
        println!("   scan {}/{}: {on} us sent={ok}", n + 1, lengths.len());
        std::thread::sleep(Duration::from_millis(2000));
    }
}

fn describe_output(out: &Output) -> String {
    format!(
        "keys {:?} mouse {:?} wheel {} move {:+.0},{:+.0}",
        out.keys, out.mouse_buttons, out.wheel, out.mouse.0, out.mouse.1
    )
}

fn round(v: f32) -> f32 {
    let r = (v / STEP).round() * STEP;
    if r == 0.0 { 0.0 } else { r }
}

fn stick(s: Stick) -> String {
    format!("{:+.1},{:+.1}", round(s.x), round(s.y))
}

fn touch(t: Touch) -> String {
    if t.touched {
        stick(t.position())
    } else {
        "--".into()
    }
}

fn describe(pad: &PadState, raw: &[i32], show_motion: bool) -> String {
    let mut line = format!(
        "L {} R {} LT {:.1} RT {:.1} LP {} RP {} sdl{:?}",
        stick(pad.left_stick),
        stick(pad.right_stick),
        round(pad.left_trigger),
        round(pad.right_trigger),
        touch(pad.left_pad),
        touch(pad.right_pad),
        raw,
    );
    if let Some(m) = pad.motion.filter(|_| show_motion) {
        let g = m.gyro.map(round);
        line += &format!(" gyro {:+.1} {:+.1} {:+.1}", g[0], g[1], g[2]);
    }
    line
}

fn action_names(engine: &Engine) -> (Vec<String>, Vec<String>) {
    let mut digital = Vec::new();
    let mut analog = Vec::new();
    let manifest = &engine.config().manifest;
    for set in manifest
        .sets
        .iter()
        .chain(manifest.layers.iter().map(|l| &l.actions))
    {
        digital.extend(set.digital.iter().map(|d| d.name.clone()));
        analog.extend(set.analog.iter().map(|a| a.name.clone()));
    }
    digital.sort_unstable();
    digital.dedup();
    analog.sort_unstable();
    analog.dedup();
    (digital, analog)
}

fn fired(engine: &Engine, (digital, analog): &(Vec<String>, Vec<String>)) -> String {
    let mut out = Vec::new();
    for name in digital {
        let handle = engine.digital_action_handle(name);
        if handle.is_some_and(|h| engine.digital(h).state) {
            out.push(name.clone());
        }
    }
    for name in analog {
        let Some(h) = engine.analog_action_handle(name) else {
            continue;
        };
        let data = engine.analog(h);
        if round(data.x) != 0.0 || round(data.y) != 0.0 {
            out.push(format!(
                "{name}({:+.1},{:+.1})",
                round(data.x),
                round(data.y)
            ));
        }
    }
    out.join(" ")
}
