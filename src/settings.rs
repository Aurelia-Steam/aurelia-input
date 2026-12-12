//! User settings for the daemon.

use serde::{Deserialize, Serialize};

use crate::device::{CLICK_PULSE_MICROS, Chime};
use crate::engine::Tuning;
use crate::mode::{HOLD_SECONDS, Mode};

/// Popup display time default.
pub const POPUP_MS: u32 = 4000;
/// Built-in desktop layout id.
pub const DESKTOP_LAYOUT: &str = "desktop";

/// Medium tick length per trackpad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TickMicros {
    pub left: u16,
    pub right: u16,
}

impl Default for TickMicros {
    fn default() -> Self {
        Self {
            left: crate::device::TICK_MICROS,
            right: crate::device::TICK_MICROS,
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
}

/// Everything users can tune.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub tuning: Tuning,
    pub chime: Chime,
    /// Trackpad click pulse length.
    pub click_pulse_micros: u16,
    /// Medium tick µs, scales low/high.
    pub trackpad_tick_micros: TickMicros,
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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tuning: Tuning::default(),
            chime: Chime::default(),
            click_pulse_micros: CLICK_PULSE_MICROS,
            trackpad_tick_micros: TickMicros::default(),
            mode_hold_seconds: HOLD_SECONDS,
            popup: Popup::default(),
            start_mode: Mode::Gamepad,
            desktop_layout: DESKTOP_LAYOUT.into(),
            gamepad_layout: None,
            led_brightness: None,
            input_backend: InputBackend::Sdl,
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
        let TickMicros { left, right } = self.trackpad_tick_micros;
        if left > 20000 || right > 20000 {
            out.push("trackpad_tick_micros must be 0..20000".into());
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
