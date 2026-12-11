//! Physical controller state, Steam convention.

/// Physical buttons the engine reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

/// Stick axes, -1 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Stick {
    pub x: f32,
    /// Up is positive.
    pub y: f32,
}

/// Trackpad contact, -1 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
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
#[derive(Debug, Clone, Copy, PartialEq, Default)]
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
