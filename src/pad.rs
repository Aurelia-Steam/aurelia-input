//! Physical controller state, Steam convention.

use serde::Serialize;

/// Physical buttons the engine reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Button {
    A,
    B,
    X,
    Y,
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
    LeftBumper,
    RightBumper,
    /// Menu / options button.
    Start,
    /// View / share / select.
    Back,
    Guide,
    LeftStick,
    RightStick,
    /// Upper back grips (L4, R4).
    LeftPaddle1,
    RightPaddle1,
    /// Lower back grips (L5, R5).
    LeftPaddle2,
    RightPaddle2,
    /// Quick access / three dots.
    Capture,
    LeftPadClick,
    RightPadClick,
    /// Thumb resting on stick.
    LeftStickTouch,
    RightStickTouch,
    /// Hand resting on grip sensor.
    LeftHandTouch,
    RightHandTouch,
}

impl Button {
    /// Every button, in bit order.
    pub const ALL: [Button; 26] = [
        Button::A,
        Button::B,
        Button::X,
        Button::Y,
        Button::DpadUp,
        Button::DpadDown,
        Button::DpadLeft,
        Button::DpadRight,
        Button::LeftBumper,
        Button::RightBumper,
        Button::Start,
        Button::Back,
        Button::Guide,
        Button::LeftStick,
        Button::RightStick,
        Button::LeftPaddle1,
        Button::RightPaddle1,
        Button::LeftPaddle2,
        Button::RightPaddle2,
        Button::Capture,
        Button::LeftPadClick,
        Button::RightPadClick,
        Button::LeftStickTouch,
        Button::RightStickTouch,
        Button::LeftHandTouch,
        Button::RightHandTouch,
    ];
}

/// Stick axes, -1 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct Stick {
    pub x: f32,
    /// Up is positive.
    pub y: f32,
}

/// Trackpad contact, -1 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct Touch {
    pub touched: bool,
    pub x: f32,
    /// Up is positive.
    pub y: f32,
}

impl Touch {
    /// Position, zero when not touched.
    pub fn position(&self) -> Stick {
        if self.touched {
            Stick {
                x: self.x,
                y: self.y,
            }
        } else {
            Stick::default()
        }
    }
}

/// Motion sensor reading, SDL axes.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct Motion {
    /// Radians per second: pitch, yaw, roll.
    pub gyro: [f32; 3],
    /// Metres per second squared.
    pub accel: [f32; 3],
}

/// One frame of pad input.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PadState {
    pub(crate) buttons: u32,
    pub left_stick: Stick,
    pub right_stick: Stick,
    /// Triggers, 0 to 1.
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub left_pad: Touch,
    pub right_pad: Touch,
    /// None without motion sensors.
    pub motion: Option<Motion>,
}

impl PadState {
    pub fn pressed(&self, button: Button) -> bool {
        self.buttons & bit(button) != 0
    }

    pub fn set(&mut self, button: Button, down: bool) {
        if down {
            self.buttons |= bit(button);
        } else {
            self.buttons &= !bit(button);
        }
    }

    /// Held buttons, bit order.
    pub fn held(&self) -> Vec<Button> {
        Button::ALL
            .into_iter()
            .filter(|&b| self.pressed(b))
            .collect()
    }

    /// Builder: press one button.
    pub fn with(mut self, button: Button) -> Self {
        self.set(button, true);
        self
    }
}

fn bit(button: Button) -> u32 {
    1 << button as u8
}

#[cfg(test)]
mod tests;
