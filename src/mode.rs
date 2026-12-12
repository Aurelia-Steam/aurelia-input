//! Desktop and gamepad mode switch.

use crate::pad::{Button, PadState};

/// Hold time that switches modes.
pub const HOLD_SECONDS: f32 = 1.0;
/// Start tap length after short press.
pub const TAP_SECONDS: f32 = 0.05;

/// What the controller drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Virtual pad for games.
    Gamepad,
    /// Keyboard and mouse.
    Desktop,
}

impl Mode {
    /// Both modes, menu order.
    pub const ALL: [Mode; 2] = [Mode::Gamepad, Mode::Desktop];

    /// Short name for menus, popups.
    pub fn label(self) -> &'static str {
        match self {
            Self::Gamepad => "Gamepad",
            Self::Desktop => "Desktop",
        }
    }

    /// Freedesktop icon name.
    pub fn icon_name(self) -> &'static str {
        match self {
            Self::Gamepad => "input-gaming",
            Self::Desktop => "input-mouse",
        }
    }

    /// What the controller drives.
    pub fn description(self) -> &'static str {
        match self {
            Self::Gamepad => "Controller drives the virtual gamepad.",
            Self::Desktop => "Controller drives mouse and keyboard.",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Gamepad => Self::Desktop,
            Self::Desktop => Self::Gamepad,
        }
    }
}

/// Long press toggles; short press taps.
#[derive(Debug, Clone)]
pub struct ModeSwitch {
    button: Button,
    mode: Mode,
    held: f32,
    fired: bool,
    tap_left: f32,
}

impl ModeSwitch {
    /// Switch on the menu button.
    pub fn new(mode: Mode) -> Self {
        Self::with_button(mode, Button::Start)
    }

    pub fn with_button(mode: Mode, button: Button) -> Self {
        Self {
            button,
            mode,
            held: 0.0,
            fired: false,
            tap_left: 0.0,
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Set mode from elsewhere, e.g. tray.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    /// Filter a frame; reports a switch.
    pub fn update(&mut self, pad: &PadState, seconds: f32) -> (PadState, Option<Mode>) {
        let mut out = *pad;
        // Held button is ours until release.
        out.set(self.button, false);
        let mut switched = None;
        if pad.pressed(self.button) {
            self.held += seconds;
            if !self.fired && self.held >= HOLD_SECONDS {
                self.fired = true;
                self.mode = self.mode.toggled();
                switched = Some(self.mode);
            }
        } else {
            if self.held > 0.0 && !self.fired {
                self.tap_left = TAP_SECONDS;
            }
            self.held = 0.0;
            self.fired = false;
        }
        if self.tap_left > 0.0 {
            out.set(self.button, true);
            self.tap_left -= seconds;
        }
        (out, switched)
    }
}

#[cfg(test)]
mod tests;
