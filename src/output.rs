//! Virtual pad output, Xbox 360 layout.

#[cfg(all(feature = "uinput", target_os = "linux"))]
mod uinput;
#[cfg(all(feature = "uinput", target_os = "linux"))]
pub use uinput::VirtualPad;

use crate::pad::{Button, PadState};

/// Linux input codes the pad uses.
pub mod code {
    pub const EV_KEY: u16 = 0x01;
    pub const EV_ABS: u16 = 0x03;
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

/// Is this device our pad?
pub fn is_virtual(vendor: u16, product: u16, version: u16) -> bool {
    (vendor, product, version) == (VENDOR, PRODUCT, VERSION)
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

#[cfg(test)]
mod tests;
