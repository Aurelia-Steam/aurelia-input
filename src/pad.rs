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
    LeftPaddle1,
    RightPaddle1,
    LeftPaddle2,
    RightPaddle2,
    Capture,
}

/// Stick axes, -1 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Stick {
    pub x: f32,
    /// Up is positive.
    pub y: f32,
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
