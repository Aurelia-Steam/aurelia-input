//! User settings for the daemon.

use serde::{Deserialize, Serialize};

use crate::device::{CLICK_PULSE_MICROS, Chime};
use crate::engine::Tuning;
use crate::mode::{HOLD_SECONDS, Mode};

/// Popup display time default.
pub const POPUP_MS: u32 = 4000;
/// Built-in desktop layout id.
pub const DESKTOP_LAYOUT: &str = "desktop";

/// Medium tick gain per trackpad, dB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TickGain {
    pub left: i8,
    pub right: i8,
}

impl Default for TickGain {
    fn default() -> Self {
        Self {
            left: crate::device::STEAM_TICK_GAIN_DB,
            right: crate::device::STEAM_TICK_GAIN_DB,
        }
    }
}

/// Mode popup on screen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Popup {
    pub enabled: bool,
    pub ms: u32,
}

impl Default for Popup {
    fn default() -> Self {
        Self {
            enabled: true,
            ms: POPUP_MS,
        }
    }
}

/// Where controller input comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InputBackend {
    /// SDL3 HIDAPI, owns the controller.
    #[default]
    Sdl,
    /// hid-steam's evdev devices, grabbed.
    Evdev,
    /// SDL, registered exactly like Steam.
    Steam,
}

/// Windows driver for virtual pads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PadOutput {
    /// ViGEmBus: installed, retired.
    #[default]
    Vigem,
    /// VIIPER over usbip-win2.
    Viiper,
}

/// Everything users can tune.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub tuning: Tuning,
    pub chime: Chime,
    /// Trackpad click pulse length.
    pub click_pulse_micros: u16,
    /// Medium tick dB; -40 is off.
    pub trackpad_tick_gain_db: TickGain,
    /// Hold ≡ this long to switch.
    #[serde(serialize_with = "short_f32")]
    pub mode_hold_seconds: f32,
    pub popup: Popup,
    /// Mode after daemon start.
    pub start_mode: Mode,
    /// Layout id for desktop mode.
    pub desktop_layout: String,
    /// Gamepad layout outside sessions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamepad_layout: Option<String>,
    /// Steam button LED, 0 to 100.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub led_brightness: Option<u8>,
    /// Read on daemon start only.
    pub input_backend: InputBackend,
    /// Use Steam's layout for Steam games.
    pub steam_game_layouts: bool,
    /// Windows only; switches live.
    pub pad_output: PadOutput,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tuning: Tuning::default(),
            chime: Chime::default(),
            click_pulse_micros: CLICK_PULSE_MICROS,
            trackpad_tick_gain_db: TickGain::default(),
            mode_hold_seconds: HOLD_SECONDS,
            popup: Popup::default(),
            start_mode: Mode::Gamepad,
            desktop_layout: DESKTOP_LAYOUT.into(),
            gamepad_layout: None,
            led_brightness: None,
            input_backend: InputBackend::Sdl,
            steam_game_layouts: true,
            pad_output: PadOutput::Vigem,
        }
    }
}

impl Settings {
    /// Values the daemon refuses.
    pub fn problems(&self) -> Vec<String> {
        let mut out = self.tuning.problems();
        if !(0.1..=10.0).contains(&self.mode_hold_seconds) {
            out.push("mode_hold_seconds must be 0.1..10".into());
        }
        if !(500..=60000).contains(&self.popup.ms) {
            out.push("popup.ms must be 500..60000".into());
        }
        let TickGain { left, right } = self.trackpad_tick_gain_db;
        let range = crate::device::TICK_GAIN_OFF..=crate::device::TICK_GAIN_MAX;
        if !range.contains(&left) || !range.contains(&right) {
            out.push("trackpad_tick_gain_db must be -40..12".into());
        }
        if self.led_brightness.is_some_and(|b| b > 100) {
            out.push("led_brightness must be 0..100".into());
        }
        if !(20..=20000).contains(&self.chime.desktop_hz)
            || !(20..=20000).contains(&self.chime.gamepad_hz)
        {
            out.push("chime hz must be 20..20000".into());
        }
        out
    }

    /// Apply a JSON-style partial update.
    pub fn merged(&self, patch: &serde_json::Value) -> Result<Self, String> {
        let mut base = serde_json::to_value(self).map_err(|e| e.to_string())?;
        merge(&mut base, patch);
        let next: Self = serde_json::from_value(base).map_err(|e| e.to_string())?;
        let problems = next.problems();
        if problems.is_empty() {
            Ok(next)
        } else {
            Err(problems.join("; "))
        }
    }
}

/// f32 as its shortest decimal.
pub fn short_f32<S: serde::Serializer>(value: &f32, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f64(value.to_string().parse().unwrap_or(f64::from(*value)))
}

/// Deep merge; null removes keys.
fn merge(base: &mut serde_json::Value, patch: &serde_json::Value) {
    use serde_json::Value;
    match (base, patch) {
        (Value::Object(b), Value::Object(p)) => {
            for (k, v) in p {
                if v.is_null() {
                    b.remove(k);
                } else {
                    merge(b.entry(k.clone()).or_insert(Value::Null), v);
                }
            }
        }
        (slot, value) => *slot = value.clone(),
    }
}

#[cfg(test)]
mod tests;
