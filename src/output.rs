//! Virtual pad output, Xbox 360 layout.

pub mod keys;
#[cfg(all(feature = "uinput", target_os = "linux"))]
mod uinput;
#[cfg(all(feature = "uinput", target_os = "linux"))]
pub use uinput::{VirtualDesktop, VirtualPad};
#[cfg(all(feature = "windows-output", windows))]
mod viiper;
#[cfg(all(feature = "windows-output", windows))]
pub use viiper::viiper_report;
#[cfg(all(feature = "windows-output", windows))]
mod windows;
#[cfg(all(feature = "windows-output", windows))]
pub use windows::{
    VirtualDesktop, VirtualPad, WinKey, inputs, rumble_from_xinput, win_key, xinput_report,
};

use std::collections::HashMap;

use crate::engine::Output;
use crate::pad::{Button, PadState};

/// Linux input codes the pad uses.
pub mod code {
    pub const EV_KEY: u16 = 0x01;
    pub const EV_REL: u16 = 0x02;
    pub const EV_ABS: u16 = 0x03;
    pub const REL_X: u16 = 0x00;
    pub const REL_Y: u16 = 0x01;
    pub const REL_WHEEL: u16 = 0x08;
    pub const BTN_A: u16 = 0x130;
    pub const BTN_B: u16 = 0x131;
    pub const BTN_X: u16 = 0x133;
    pub const BTN_Y: u16 = 0x134;
    pub const BTN_TL: u16 = 0x136;
    pub const BTN_TR: u16 = 0x137;
    pub const BTN_SELECT: u16 = 0x13a;
    pub const BTN_START: u16 = 0x13b;
    pub const BTN_MODE: u16 = 0x13c;
    pub const BTN_THUMBL: u16 = 0x13d;
    pub const BTN_THUMBR: u16 = 0x13e;
    pub const ABS_X: u16 = 0x00;
    pub const ABS_Y: u16 = 0x01;
    pub const ABS_Z: u16 = 0x02;
    pub const ABS_RX: u16 = 0x03;
    pub const ABS_RY: u16 = 0x04;
    pub const ABS_RZ: u16 = 0x05;
    pub const ABS_HAT0X: u16 = 0x10;
    pub const ABS_HAT0Y: u16 = 0x11;
}

/// Buttons as the xpad driver reports.
pub const XBOX_BUTTONS: [(Button, u16); 11] = [
    (Button::A, code::BTN_A),
    (Button::B, code::BTN_B),
    (Button::X, code::BTN_X),
    (Button::Y, code::BTN_Y),
    (Button::LeftBumper, code::BTN_TL),
    (Button::RightBumper, code::BTN_TR),
    (Button::Back, code::BTN_SELECT),
    (Button::Start, code::BTN_START),
    (Button::Guide, code::BTN_MODE),
    (Button::LeftStick, code::BTN_THUMBL),
    (Button::RightStick, code::BTN_THUMBR),
];

/// Stick range, as xpad.
pub const STICK_MAX: i32 = 32767;
pub const STICK_MIN: i32 = -32768;
/// Trigger range, as xpad.
pub const TRIGGER_MAX: i32 = 255;

/// Xbox 360 ids, for app mappings.
pub const VENDOR: u16 = 0x045e;
pub const PRODUCT: u16 = 0x028e;
/// Marks our own virtual pad.
pub const VERSION: u16 = 0xa11e;

/// Steam Virtual Gamepad ids.
pub const STEAM_VENDOR: u16 = 0x28de;
pub const STEAM_PRODUCT: u16 = 0x11ff;
pub const STEAM_VERSION: u16 = 1;

/// How a virtual pad presents itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadIdentity {
    /// Xbox 360 ids, our name.
    Aurelia,
    /// Exactly like Steam's, numbered.
    Steam(u8),
}

impl PadIdentity {
    /// Device name apps see.
    pub fn name(self) -> String {
        match self {
            Self::Aurelia => "Aurelia Virtual Gamepad".into(),
            Self::Steam(n) => format!("Microsoft X-Box 360 pad {n}"),
        }
    }

    /// Vendor, product, version.
    pub fn ids(self) -> (u16, u16, u16) {
        match self {
            Self::Aurelia => (VENDOR, PRODUCT, VERSION),
            Self::Steam(_) => (STEAM_VENDOR, STEAM_PRODUCT, STEAM_VERSION),
        }
    }

    /// Steam's sticks are symmetric.
    pub fn stick_min(self) -> i32 {
        match self {
            Self::Aurelia => STICK_MIN,
            Self::Steam(_) => -STICK_MAX,
        }
    }
}

/// Game env: SDL sees Steam pads.
pub fn steam_game_env(ignore: Option<&str>) -> [(&'static str, String); 2] {
    let tritons = crate::device::hidsteam::TRITON_PRODUCTS
        .iter()
        .map(|p| format!("0x28DE/0x{p:04X}"));
    let list: Vec<String> = ignore
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .into_iter()
        .chain(tritons)
        .collect();
    [
        ("SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD", "1".into()),
        ("SDL_GAMECONTROLLER_IGNORE_DEVICES", list.join(",")),
    ]
}

/// Ours, or any Steam virtual pad?
pub fn is_virtual(vendor: u16, product: u16, version: u16) -> bool {
    (vendor, product, version) == (VENDOR, PRODUCT, VERSION)
        || (vendor, product) == (STEAM_VENDOR, STEAM_PRODUCT)
}

/// One evdev event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub kind: u16,
    pub code: u16,
    pub value: i32,
}

fn stick_axis(v: f32) -> i32 {
    (v.clamp(-1.0, 1.0) * STICK_MAX as f32).round() as i32
}

fn trigger_axis(v: f32) -> i32 {
    (v.clamp(0.0, 1.0) * TRIGGER_MAX as f32).round() as i32
}

fn hat(plus: bool, minus: bool) -> i32 {
    i32::from(plus) - i32::from(minus)
}

/// Full pad state as events.
pub fn xbox_frame(pad: &PadState) -> Vec<Event> {
    let key = |code, down: bool| Event {
        kind: code::EV_KEY,
        code,
        value: i32::from(down),
    };
    let abs = |code, value| Event {
        kind: code::EV_ABS,
        code,
        value,
    };
    let mut events: Vec<Event> = XBOX_BUTTONS
        .iter()
        .map(|&(button, c)| key(c, pad.pressed(button)))
        .collect();
    // evdev Y grows downward.
    events.extend([
        abs(code::ABS_X, stick_axis(pad.left_stick.x)),
        abs(code::ABS_Y, -stick_axis(pad.left_stick.y)),
        abs(code::ABS_RX, stick_axis(pad.right_stick.x)),
        abs(code::ABS_RY, -stick_axis(pad.right_stick.y)),
        abs(code::ABS_Z, trigger_axis(pad.left_trigger)),
        abs(code::ABS_RZ, trigger_axis(pad.right_trigger)),
        abs(
            code::ABS_HAT0X,
            hat(
                pad.pressed(Button::DpadRight),
                pad.pressed(Button::DpadLeft),
            ),
        ),
        abs(
            code::ABS_HAT0Y,
            hat(pad.pressed(Button::DpadDown), pad.pressed(Button::DpadUp)),
        ),
    ]);
    events
}

/// Keyboard and mouse change tracker.
#[derive(Debug, Default)]
pub struct DesktopState {
    keys: Vec<u16>,
    /// Sub-pixel motion carried over.
    remainder: (f32, f32),
}

impl DesktopState {
    /// Events turning last frame into this.
    pub fn frame(&mut self, out: &Output) -> Vec<Event> {
        let mut held: Vec<u16> = out
            .keys
            .iter()
            .filter_map(|k| keys::key_code(k))
            .chain(out.mouse_buttons.iter().filter_map(|b| keys::mouse_code(b)))
            .collect();
        held.sort_unstable();
        held.dedup();
        let key = |c, down: bool| Event {
            kind: code::EV_KEY,
            code: c,
            value: i32::from(down),
        };
        let rel = |c, value| Event {
            kind: code::EV_REL,
            code: c,
            value,
        };
        let mut events: Vec<Event> = self
            .keys
            .iter()
            .filter(|c| !held.contains(c))
            .map(|&c| key(c, false))
            .collect();
        events.extend(
            held.iter()
                .filter(|c| !self.keys.contains(c))
                .map(|&c| key(c, true)),
        );
        self.keys = held;
        let x = self.remainder.0 + out.mouse.0;
        let y = self.remainder.1 + out.mouse.1;
        let (whole_x, whole_y) = (x.trunc(), y.trunc());
        self.remainder = (x - whole_x, y - whole_y);
        if whole_x != 0.0 {
            events.push(rel(code::REL_X, whole_x as i32));
        }
        if whole_y != 0.0 {
            events.push(rel(code::REL_Y, whole_y as i32));
        }
        if out.wheel != 0 {
            events.push(rel(code::REL_WHEEL, out.wheel));
        }
        events
    }
}

/// Rumble for the real controller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rumble {
    /// Heavy motor, 0 to 1.
    pub low: f32,
    /// Light motor, 0 to 1.
    pub high: f32,
    /// Duration; u32::MAX plays until stopped.
    pub ms: u32,
}

impl Rumble {
    pub const STOP: Self = Self {
        low: 0.0,
        high: 0.0,
        ms: 0,
    };
}

/// Rumble effects games uploaded.
#[derive(Debug, Default)]
pub struct RumbleEffects {
    /// id to strong, weak, length.
    effects: HashMap<i16, (u16, u16, u16)>,
}

impl RumbleEffects {
    pub fn upload(&mut self, id: i16, strong: u16, weak: u16, length_ms: u16) {
        self.effects.insert(id, (strong, weak, length_ms));
    }

    pub fn erase(&mut self, id: i16) {
        self.effects.remove(&id);
    }

    /// Play or stop one effect.
    pub fn play(&self, id: i16, count: i32) -> Option<Rumble> {
        let &(strong, weak, length) = self.effects.get(&id)?;
        if count <= 0 {
            return Some(Rumble::STOP);
        }
        let level = |v: u16| f32::from(v) / f32::from(u16::MAX);
        Some(Rumble {
            low: level(strong),
            high: level(weak),
            ms: if length == 0 {
                u32::MAX
            } else {
                u32::from(length)
            },
        })
    }
}

#[cfg(test)]
mod tests;
