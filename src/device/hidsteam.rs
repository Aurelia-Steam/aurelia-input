//! hid-steam's evdev devices, pure mapping.
//!
//! Source: Linux drivers/hid/hid-steam.c.
//! Scaling matches SDL's Triton driver.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::pad::{Button, Motion, PadState, Stick, Touch};

/// Valve's USB vendor id.
pub const VALVE: u16 = 0x28de;
/// Triton: wired, BLE, puck, Steam Machine.
pub const TRITON_PRODUCTS: [u16; 4] = [0x1302, 0x1303, 0x1304, 0x1305];
/// Gamepad names hid-steam registers.
pub const GAMEPAD_NAMES: [&str; 2] = ["Wireless Steam Controller", "Steam Controller"];
/// Motion device name, non-Deck.
pub const MOTION_NAME: &str = "Steam Controller Motion Sensors";

/// Linux input codes hid-steam uses.
pub mod code {
    pub const BTN_THUMB: u16 = 0x121;
    pub const BTN_THUMB2: u16 = 0x122;
    pub const BTN_BASE: u16 = 0x126;
    pub const BTN_A: u16 = 0x130;
    pub const BTN_B: u16 = 0x131;
    /// Same code as BTN_NORTH.
    pub const BTN_X: u16 = 0x133;
    /// Same code as BTN_WEST.
    pub const BTN_Y: u16 = 0x134;
    pub const BTN_TL: u16 = 0x136;
    pub const BTN_TR: u16 = 0x137;
    pub const BTN_TL2: u16 = 0x138;
    pub const BTN_TR2: u16 = 0x139;
    pub const BTN_SELECT: u16 = 0x13a;
    pub const BTN_START: u16 = 0x13b;
    pub const BTN_MODE: u16 = 0x13c;
    pub const BTN_THUMBL: u16 = 0x13d;
    pub const BTN_THUMBR: u16 = 0x13e;
    pub const BTN_DPAD_UP: u16 = 0x220;
    pub const BTN_DPAD_DOWN: u16 = 0x221;
    pub const BTN_DPAD_LEFT: u16 = 0x222;
    pub const BTN_DPAD_RIGHT: u16 = 0x223;
    pub const BTN_GRIPL: u16 = 0x224;
    pub const BTN_GRIPR: u16 = 0x225;
    pub const BTN_GRIPL2: u16 = 0x226;
    pub const BTN_GRIPR2: u16 = 0x227;
    pub const ABS_X: u16 = 0x00;
    pub const ABS_Y: u16 = 0x01;
    pub const ABS_Z: u16 = 0x02;
    pub const ABS_RX: u16 = 0x03;
    pub const ABS_RY: u16 = 0x04;
    pub const ABS_RZ: u16 = 0x05;
    pub const ABS_HAT0X: u16 = 0x10;
    pub const ABS_HAT0Y: u16 = 0x11;
    pub const ABS_HAT1X: u16 = 0x12;
    pub const ABS_HAT1Y: u16 = 0x13;
    pub const ABS_HAT2X: u16 = 0x14;
    pub const ABS_HAT2Y: u16 = 0x15;
}

/// steam_ibex_button_mappings, by raw meaning.
pub const BUTTONS: [(u16, Button); 22] = [
    (code::BTN_A, Button::A),
    (code::BTN_B, Button::B),
    (code::BTN_X, Button::X),
    (code::BTN_Y, Button::Y),
    (code::BTN_BASE, Button::Capture),
    (code::BTN_THUMBR, Button::RightStick),
    // The ≡ button.
    (code::BTN_START, Button::Start),
    (code::BTN_GRIPR, Button::RightPaddle1),
    (code::BTN_GRIPR2, Button::RightPaddle2),
    (code::BTN_TR, Button::RightBumper),
    (code::BTN_DPAD_DOWN, Button::DpadDown),
    (code::BTN_DPAD_RIGHT, Button::DpadRight),
    (code::BTN_DPAD_LEFT, Button::DpadLeft),
    (code::BTN_DPAD_UP, Button::DpadUp),
    (code::BTN_SELECT, Button::Back),
    (code::BTN_THUMBL, Button::LeftStick),
    (code::BTN_MODE, Button::Guide),
    (code::BTN_GRIPL, Button::LeftPaddle1),
    (code::BTN_GRIPL2, Button::LeftPaddle2),
    (code::BTN_TL, Button::LeftBumper),
    (code::BTN_THUMB2, Button::RightPadClick),
    (code::BTN_THUMB, Button::LeftPadClick),
];

/// Axis full scale.
const FULL: f32 = 32767.0;
/// SDL: ±2000 °/s over 16 bits.
pub const GYRO_RAD_PER_UNIT: f32 = 2000.0 / 32768.0 * (std::f32::consts::PI / 180.0);
/// SDL: ±2 g over 16 bits.
pub const ACCEL_MS2_PER_UNIT: f32 = 2.0 * 9.80665 / 32768.0;

fn unit(raw: i32) -> f32 {
    (raw as f32 / FULL).clamp(-1.0, 1.0)
}

/// Zero means lifted; hid-steam reports so.
fn touch(x: i32, y: i32) -> Touch {
    Touch {
        touched: x != 0 || y != 0,
        x: unit(x),
        // Raw pad Y is up already.
        y: unit(y),
    }
}

/// Gamepad device state to PadState.
pub fn pad_from_evdev(key: impl Fn(u16) -> bool, abs: impl Fn(u16) -> i32) -> PadState {
    let mut pad = PadState::default();
    for (code, button) in BUTTONS {
        pad.set(button, key(code));
    }
    // Kernel negates Y: down positive.
    let stick = |x, y| Stick {
        x: unit(abs(x)),
        y: -unit(abs(y)),
    };
    pad.left_stick = stick(code::ABS_X, code::ABS_Y);
    pad.right_stick = stick(code::ABS_RX, code::ABS_RY);
    // HAT2Y left, HAT2X right.
    pad.left_trigger = unit(abs(code::ABS_HAT2Y)).max(0.0);
    pad.right_trigger = unit(abs(code::ABS_HAT2X)).max(0.0);
    pad.left_pad = touch(abs(code::ABS_HAT0X), abs(code::ABS_HAT0Y));
    pad.right_pad = touch(abs(code::ABS_HAT1X), abs(code::ABS_HAT1Y));
    pad
}

/// Motion device state, SDL axes.
pub fn motion_from_evdev(abs: impl Fn(u16) -> i32) -> Motion {
    let axes = |a: [u16; 3], scale: f32| a.map(|c| abs(c) as f32 * scale);
    Motion {
        // Kernel already swaps to SDL order.
        gyro: axes(
            [code::ABS_RX, code::ABS_RY, code::ABS_RZ],
            GYRO_RAD_PER_UNIT,
        ),
        accel: axes([code::ABS_X, code::ABS_Y, code::ABS_Z], ACCEL_MS2_PER_UNIT),
    }
}

/// Which hid-steam device this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Gamepad,
    Motion,
}

/// Gamepad or motion, by sysfs ids.
pub fn classify(name: &str, vendor: u16, product: u16) -> Option<NodeKind> {
    if vendor != VALVE || !TRITON_PRODUCTS.contains(&product) {
        return None;
    }
    if GAMEPAD_NAMES.contains(&name) {
        Some(NodeKind::Gamepad)
    } else if name == MOTION_NAME {
        Some(NodeKind::Motion)
    } else {
        None
    }
}

/// One /sys/class/input entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputNode {
    pub kind: NodeKind,
    /// Resolved HID device directory.
    pub parent: PathBuf,
    /// e.g. /dev/input/event12.
    pub event: PathBuf,
    pub name: String,
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
}

/// One controller: gamepad plus motion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub gamepad: InputNode,
    pub motion: Option<InputNode>,
}

/// Pair devices sharing a HID parent.
pub fn pair(nodes: Vec<InputNode>) -> Vec<Found> {
    let mut by_parent: BTreeMap<PathBuf, (Option<InputNode>, Option<InputNode>)> = BTreeMap::new();
    for node in nodes {
        let slot = by_parent.entry(node.parent.clone()).or_default();
        match node.kind {
            NodeKind::Gamepad => slot.0 = Some(node),
            NodeKind::Motion => slot.1 = Some(node),
        }
    }
    by_parent
        .into_values()
        .filter_map(|(gamepad, motion)| {
            Some(Found {
                gamepad: gamepad?,
                motion,
            })
        })
        .collect()
}

/// sysfs id file, hex.
pub fn parse_hex(text: &str) -> Option<u16> {
    u16::from_str_radix(text.trim(), 16).ok()
}

/// lizard_mode parameter, "Y" or "N".
pub fn lizard_on(param: &str) -> bool {
    matches!(param.trim(), "Y" | "y" | "1")
}

/// Rumble levels, 0 to 1.
pub fn rumble_levels(low: f32, high: f32) -> (u16, u16) {
    let level = |v: f32| (v.clamp(0.0, 1.0) * f32::from(u16::MAX)) as u16;
    (level(low), level(high))
}

/// FF replay length; 0 plays forever.
pub fn ff_length(ms: u32) -> u16 {
    u16::try_from(ms).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests;
