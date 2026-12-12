//! hid-steam evdev backend, Linux only.
//!
//! Never opens hidraw: that hides evdev.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use evdev::{Device, FFEffect, FFEffectData, FFEffectKind, FFReplay, FFTrigger, KeyCode};

use super::hidsteam::{self, Found, InputNode};
use super::{Change, ControllerInfo};
use crate::pad::PadState;

/// Hotplug scan period.
const RESCAN: Duration = Duration::from_millis(500);
/// Ids apart from SDL's.
const ID_BASE: u32 = 1 << 30;
/// hid-steam's lizard mode switch.
const LIZARD_PARAM: &str = "/sys/module/hid_steam/parameters/lizard_mode";

struct Open {
    info: ControllerInfo,
    /// HID device directory in sysfs.
    parent: PathBuf,
    /// Uploaded rumble effect, reused.
    rumble: Option<FFEffect>,
    gamepad: Device,
    motion: Option<Device>,
    state: PadState,
    /// Read failed; gone next update.
    dead: bool,
}

/// Tritons through hid-steam's evdev devices.
pub struct EvdevControllers {
    open: Vec<Open>,
    next_id: u32,
    scanned: Option<Instant>,
    /// Nodes we failed to open.
    failed: HashSet<PathBuf>,
}

impl EvdevControllers {
    /// Check hid-steam; no devices yet.
    pub fn init() -> Result<Self, String> {
        match fs::read_to_string(LIZARD_PARAM) {
            Ok(p) if hidsteam::lizard_on(&p) => eprintln!(
                "aurelia-input: hid-steam lizard_mode is on: the controller sends \
                 nothing until ≡ is held, and every ≡ hold toggles it back. \
                 Set it off: echo N | sudo tee {LIZARD_PARAM}"
            ),
            Ok(_) => {}
            Err(_) => eprintln!("aurelia-input: hid-steam not loaded (modprobe hid_steam)"),
        }
        Ok(Self {
            open: Vec::new(),
            next_id: ID_BASE,
            scanned: None,
            failed: HashSet::new(),
        })
    }

    /// Read every pad; hotplug changes.
    pub fn update(&mut self) -> Vec<Change> {
        for open in &mut self.open {
            open.read();
        }
        let died = self.open.iter().any(|o| o.dead);
        let due = self.scanned.is_none_or(|t| t.elapsed() >= RESCAN);
        if !died && !due {
            return Vec::new();
        }
        self.scanned = Some(Instant::now());
        let found = hidsteam::pair(scan(Path::new("/sys/class/input")));
        let mut changes = Vec::new();
        self.open.retain(|o| {
            let keep = !o.dead
                && found
                    .iter()
                    .any(|f| f.gamepad.parent == o.parent && o.info.path == path_text(&f.gamepad));
            if !keep {
                changes.push(Change::Removed(o.info.id));
            }
            keep
        });
        let live: HashSet<&Path> = found.iter().map(|f| f.gamepad.event.as_path()).collect();
        self.failed.retain(|p| live.contains(p.as_path()));
        for f in &found {
            if let Some(open) = self.open.iter_mut().find(|o| o.parent == f.gamepad.parent) {
                // Motion registers after the gamepad.
                if open.motion.is_none()
                    && let Some(m) = &f.motion
                {
                    open.motion = open_motion(m);
                    open.info.motion = open.motion.is_some();
                }
                continue;
            }
            if self.failed.contains(&f.gamepad.event) {
                continue;
            }
            match self.connect(f) {
                Ok(open) => {
                    changes.push(Change::Added(open.info.clone()));
                    self.open.push(open);
                }
                Err(e) => {
                    eprintln!("aurelia-input: {}: {e}", f.gamepad.event.display());
                    self.failed.insert(f.gamepad.event.clone());
                }
            }
        }
        changes
    }

    fn connect(&mut self, f: &Found) -> Result<Open, String> {
        let mut gamepad = Device::open(&f.gamepad.event).map_err(|e| e.to_string())?;
        // Games then see only ours.
        if let Err(e) = gamepad.grab() {
            eprintln!(
                "aurelia-input: could not grab {}: {e}",
                f.gamepad.event.display()
            );
        }
        let motion = f.motion.as_ref().and_then(open_motion);
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(ID_BASE);
        let mut open = Open {
            info: ControllerInfo {
                id,
                name: f.gamepad.name.clone(),
                vendor: f.gamepad.vendor,
                product: f.gamepad.product,
                version: f.gamepad.version,
                path: path_text(&f.gamepad),
                touchpads: 2,
                motion: motion.is_some(),
                kind: crate::kind::PadKind::SteamController,
            },
            parent: f.gamepad.parent.clone(),
            rumble: None,
            gamepad,
            motion,
            state: PadState::default(),
            dead: false,
        };
        open.read();
        Ok(open)
    }

    pub fn list(&self) -> impl Iterator<Item = &ControllerInfo> {
        self.open.iter().map(|o| &o.info)
    }

    /// State as of the last update.
    pub fn state(&self, id: u32) -> Option<PadState> {
        self.open.iter().find(|o| o.info.id == id).map(|o| o.state)
    }

    /// Rumble through hid-steam's FF_RUMBLE.
    pub fn rumble(&mut self, id: u32, low: f32, high: f32, ms: u32) -> bool {
        let Some(open) = self.open.iter_mut().find(|o| o.info.id == id) else {
            return false;
        };
        let (strong, weak) = hidsteam::rumble_levels(low, high);
        if strong == 0 && weak == 0 {
            return open.rumble.as_mut().is_none_or(|e| e.stop().is_ok());
        }
        let data = FFEffectData {
            direction: 0,
            trigger: FFTrigger::default(),
            replay: FFReplay {
                length: hidsteam::ff_length(ms),
                delay: 0,
            },
            // hid-steam: strong left, weak right.
            kind: FFEffectKind::Rumble {
                strong_magnitude: strong,
                weak_magnitude: weak,
            },
        };
        if let Some(effect) = open.rumble.as_mut() {
            return effect.update(data).and_then(|()| effect.play(1)).is_ok();
        }
        match open.gamepad.upload_ff_effect(data) {
            Ok(mut effect) => {
                let played = effect.play(1).is_ok();
                open.rumble = Some(effect);
                played
            }
            Err(_) => false,
        }
    }
}

impl Open {
    /// Kernel state via ioctl, no events.
    fn read(&mut self) {
        let keys = self.gamepad.get_key_state();
        let abs = self.gamepad.get_abs_state();
        let (Ok(keys), Ok(abs)) = (keys, abs) else {
            self.dead = true;
            return;
        };
        let value = |c: u16| abs.get(usize::from(c)).map_or(0, |a| a.value);
        let mut pad = hidsteam::pad_from_evdev(|c| keys.contains(KeyCode(c)), value);
        if let Some(motion) = &self.motion {
            match motion.get_abs_state() {
                Ok(m) => {
                    let value = |c: u16| m.get(usize::from(c)).map_or(0, |a| a.value);
                    pad.motion = Some(hidsteam::motion_from_evdev(value));
                }
                Err(_) => self.motion = None,
            }
        }
        self.state = pad;
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // Stop rumble, give devices back.
        if let Some(effect) = self.rumble.as_mut() {
            let _ = effect.stop();
        }
        let _ = self.gamepad.ungrab();
        if let Some(m) = self.motion.as_mut() {
            let _ = m.ungrab();
        }
    }
}

/// Opening it turns the IMU on.
fn open_motion(node: &InputNode) -> Option<Device> {
    let mut device = Device::open(&node.event).ok()?;
    let _ = device.grab();
    Some(device)
}

fn path_text(node: &InputNode) -> String {
    node.event.display().to_string()
}

/// hid-steam nodes under /sys/class/input.
fn scan(class: &Path) -> Vec<InputNode> {
    let Ok(entries) = fs::read_dir(class) else {
        return Vec::new();
    };
    let read = |dir: &Path, file: &str| fs::read_to_string(dir.join(file)).ok();
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with("input") {
            continue;
        }
        let dir = entry.path();
        let hex = |file| read(&dir, file).and_then(|t| hidsteam::parse_hex(&t));
        let (Some(vendor), Some(product)) = (hex("id/vendor"), hex("id/product")) else {
            continue;
        };
        if vendor != hidsteam::VALVE {
            continue;
        }
        let Some(title) = read(&dir, "name") else {
            continue;
        };
        let title = title.trim_end().to_string();
        let Some(kind) = hidsteam::classify(&title, vendor, product) else {
            continue;
        };
        let Ok(parent) = fs::canonicalize(dir.join("device")) else {
            continue;
        };
        let Some(event) = event_node(&dir) else {
            continue;
        };
        out.push(InputNode {
            kind,
            parent,
            event,
            name: title,
            vendor,
            product,
            version: hex("id/version").unwrap_or(0),
        });
    }
    out
}

/// The eventN child of inputM.
fn event_node(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir).ok()?.flatten().find_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        let digits = name.strip_prefix("event")?;
        digits
            .chars()
            .all(|c| c.is_ascii_digit())
            .then(|| PathBuf::from("/dev/input").join(&name))
    })
}
