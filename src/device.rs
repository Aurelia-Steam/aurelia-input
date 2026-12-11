//! Real controllers into PadState.

#[cfg(feature = "sdl")]
mod sdl;
#[cfg(feature = "sdl")]
pub use sdl::{Change, ControllerInfo, Controllers};

use crate::pad::{Button, PadState, Stick, Touch};

/// SDL_GamepadButton numbers, positional.
pub const SDL_BUTTONS: [(i32, Button); 26] = [
    (0, Button::A),
    (1, Button::B),
    (2, Button::X),
    (3, Button::Y),
    (4, Button::Back),
    (5, Button::Guide),
    (6, Button::Start),
    (7, Button::LeftStick),
    (8, Button::RightStick),
    (9, Button::LeftBumper),
    (10, Button::RightBumper),
    (11, Button::DpadUp),
    (12, Button::DpadDown),
    (13, Button::DpadLeft),
    (14, Button::DpadRight),
    (15, Button::Capture),
    (16, Button::RightPaddle1),
    (17, Button::LeftPaddle1),
    (18, Button::RightPaddle2),
    (19, Button::LeftPaddle2),
    // Steam Controller (2026) pad clicks.
    (20, Button::LeftPadClick),
    (21, Button::RightPadClick),
    // Touch sensors, not buttons.
    (22, Button::LeftStickTouch),
    (23, Button::RightStickTouch),
    (24, Button::LeftHandTouch),
    (25, Button::RightHandTouch),
];

/// Every SDL_GamepadButton code.
pub const SDL_BUTTON_COUNT: i32 = 26;

/// SDL touchpad finger to Touch.
pub fn touch_from_sdl(down: bool, x: f32, y: f32) -> Touch {
    // SDL: 0..1, top left origin.
    Touch {
        touched: down,
        x: (x * 2.0 - 1.0).clamp(-1.0, 1.0),
        y: (1.0 - y * 2.0).clamp(-1.0, 1.0),
    }
}

/// SDL_GamepadAxis numbers.
pub mod axis {
    pub const LEFT_X: i32 = 0;
    pub const LEFT_Y: i32 = 1;
    pub const RIGHT_X: i32 = 2;
    pub const RIGHT_Y: i32 = 3;
    pub const LEFT_TRIGGER: i32 = 4;
    pub const RIGHT_TRIGGER: i32 = 5;
}

fn unit(raw: i16) -> f32 {
    (f32::from(raw) / 32767.0).clamp(-1.0, 1.0)
}

/// Raw SDL readings to PadState.
pub fn pad_from_raw(pressed: impl Fn(i32) -> bool, read: impl Fn(i32) -> i16) -> PadState {
    let mut pad = PadState::default();
    for (code, button) in SDL_BUTTONS {
        pad.set(button, pressed(code));
    }
    // SDL's Y grows downward.
    let stick = |x, y| Stick {
        x: unit(read(x)),
        y: -unit(read(y)),
    };
    pad.left_stick = stick(axis::LEFT_X, axis::LEFT_Y);
    pad.right_stick = stick(axis::RIGHT_X, axis::RIGHT_Y);
    pad.left_trigger = unit(read(axis::LEFT_TRIGGER)).max(0.0);
    pad.right_trigger = unit(read(axis::RIGHT_TRIGGER)).max(0.0);
    pad
}

#[cfg(test)]
mod tests;
