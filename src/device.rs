//! Real controllers into PadState.

#[cfg(all(feature = "evdev-input", target_os = "linux"))]
mod evdev;
pub mod hidsteam;
#[cfg(feature = "sdl")]
mod sdl;
#[cfg(all(feature = "evdev-input", target_os = "linux"))]
pub use evdev::EvdevControllers;
#[cfg(feature = "sdl")]
pub use sdl::{Controllers, sdl_error};

use crate::pad::{Button, PadState, Stick, Touch};

/// One connected controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControllerInfo {
    /// Backend id, stable while connected.
    pub id: u32,
    pub name: String,
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
    /// Device node, e.g. /dev/hidraw2.
    pub path: String,
    pub touchpads: i32,
    /// Gyro and accelerometer both on.
    pub motion: bool,
}

/// Hotplug result of one update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Added(ControllerInfo),
    Removed(u32),
}

/// Triton rumble output report.
pub const HAPTIC_RUMBLE_REPORT: u8 = 0x80;

/// Rumble report: left low, right high.
pub fn rumble_report(low: u16, high: u16) -> [u8; 10] {
    let [l0, l1] = low.to_le_bytes();
    let [h0, h1] = high.to_le_bytes();
    // Type, intensity, then per-side speed/gain.
    [HAPTIC_RUMBLE_REPORT, 0, 0, 0, l0, l1, 0, h0, h1, 0]
}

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

/// Triton log sweep output report.
pub const HAPTIC_SWEEP_REPORT: u8 = 0x84;

/// Frequency sweep, played as sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sweep {
    pub side: crate::engine::PadSide,
    /// Gain; 0 is full scale.
    pub gain_db: i8,
    pub duration_ms: u16,
    pub start_hz: u16,
    pub end_hz: u16,
}

/// Log sweep report bytes.
pub fn sweep_report(sweep: Sweep) -> [u8; 9] {
    let [d0, d1] = sweep.duration_ms.to_le_bytes();
    let [s0, s1] = sweep.start_hz.to_le_bytes();
    let [e0, e1] = sweep.end_hz.to_le_bytes();
    let [gain] = sweep.gain_db.to_le_bytes();
    [
        HAPTIC_SWEEP_REPORT,
        side_byte(sweep.side),
        gain,
        d0,
        d1,
        s0,
        s1,
        e0,
        e1,
    ]
}

/// 1 left, 2 right, 3 both.
fn side_byte(side: crate::engine::PadSide) -> u8 {
    match side {
        crate::engine::PadSide::Left => 1,
        crate::engine::PadSide::Right => 2,
    }
}

/// Triton haptic command output report.
pub const HAPTIC_COMMAND_REPORT: u8 = 0x82;
/// Triton haptic script output report.
pub const HAPTIC_SCRIPT_REPORT: u8 = 0x85;

/// Built-in haptic effect by number.
pub fn command_report(side: u8, command: u8, gain_db: i8) -> [u8; 4] {
    let [gain] = gain_db.to_le_bytes();
    [HAPTIC_COMMAND_REPORT, side, command, gain]
}

/// Stored haptic script by id.
pub fn script_report(side: u8, script: u8, gain_db: i8) -> [u8; 4] {
    let [gain] = gain_db.to_le_bytes();
    [HAPTIC_SCRIPT_REPORT, side, script, gain]
}

/// Feature report size, report id included.
pub const FEATURE_REPORT_BYTES: usize = 64;
/// Set settings feature message.
pub const SET_SETTINGS: u8 = 0x87;
/// Steam button brightness, percent.
pub const SETTING_LED_USER_BRIGHTNESS: u8 = 45;

/// Settings write, as SDL builds it.
pub fn settings_report(settings: &[(u8, u16)]) -> [u8; FEATURE_REPORT_BYTES] {
    let mut out = [0u8; FEATURE_REPORT_BYTES];
    out[0] = 1;
    out[1] = SET_SETTINGS;
    // Three bytes per setting.
    let fits = (FEATURE_REPORT_BYTES - 3) / 3;
    let settings = &settings[..settings.len().min(fits)];
    out[2] = (settings.len() * 3) as u8;
    for (i, &(num, value)) in settings.iter().enumerate() {
        let [lo, hi] = value.to_le_bytes();
        out[3 + i * 3..6 + i * 3].copy_from_slice(&[num, lo, hi]);
    }
    out
}

/// Triton LFO tone output report.
pub const HAPTIC_TONE_REPORT: u8 = 0x83;
/// Side byte for both pads.
pub const BOTH_PADS: u8 = 3;

/// Steady tone on both pads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tone {
    /// Gain; 0 is full scale.
    pub gain_db: i8,
    pub hz: u16,
    pub duration_ms: u16,
    /// Volume wobble; 0 is steady.
    pub lfo_hz: u16,
    pub lfo_depth: u8,
}

/// LFO tone report bytes.
pub fn tone_report(tone: Tone) -> [u8; 10] {
    let [h0, h1] = tone.hz.to_le_bytes();
    let [d0, d1] = tone.duration_ms.to_le_bytes();
    let [l0, l1] = tone.lfo_hz.to_le_bytes();
    let [gain] = tone.gain_db.to_le_bytes();
    [
        HAPTIC_TONE_REPORT,
        BOTH_PADS,
        gain,
        h0,
        h1,
        d0,
        d1,
        l0,
        l1,
        tone.lfo_depth,
    ]
}

/// Mode switch click, microseconds.
pub const CHIME_CLICK_MICROS: u16 = 20000;
/// Pause between click and beep.
pub const CHIME_GAP_MS: u64 = 50;
/// Desktop chime: B5, tuned by ear.
pub const CHIME_DESKTOP_HZ: u16 = 988;
/// Gamepad chime: B6, tuned by ear.
pub const CHIME_GAMEPAD_HZ: u16 = 1976;
/// Chime length.
pub const CHIME_MS: u16 = 70;
/// Chime gain below full scale.
pub const CHIME_GAIN_DB: i8 = -15;
/// Chime LFO rate.
pub const CHIME_LFO_HZ: u16 = 988;
/// Chime LFO depth.
pub const CHIME_LFO_DEPTH: u8 = 40;

/// Mode switch sound, backed by settings.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Chime {
    pub enabled: bool,
    /// Click before the beep.
    pub click_micros: u16,
    /// Pause between click and beep.
    pub gap_ms: u16,
    pub desktop_hz: u16,
    pub gamepad_hz: u16,
    pub duration_ms: u16,
    /// Gain; 0 is full scale.
    pub gain_db: i8,
    pub lfo_hz: u16,
    pub lfo_depth: u8,
}

impl Default for Chime {
    fn default() -> Self {
        Self {
            enabled: true,
            click_micros: CHIME_CLICK_MICROS,
            gap_ms: CHIME_GAP_MS as u16,
            desktop_hz: CHIME_DESKTOP_HZ,
            gamepad_hz: CHIME_GAMEPAD_HZ,
            duration_ms: CHIME_MS,
            gain_db: CHIME_GAIN_DB,
            lfo_hz: CHIME_LFO_HZ,
            lfo_depth: CHIME_LFO_DEPTH,
        }
    }
}

impl Chime {
    /// Beep pitch for a mode.
    pub fn hz(&self, mode: crate::mode::Mode) -> u16 {
        match mode {
            crate::mode::Mode::Desktop => self.desktop_hz,
            crate::mode::Mode::Gamepad => self.gamepad_hz,
        }
    }

    /// Beep report, both pads.
    pub fn report(&self, hz: u16) -> [u8; 10] {
        tone_report(Tone {
            gain_db: self.gain_db,
            hz,
            duration_ms: self.duration_ms,
            lfo_hz: self.lfo_hz,
            lfo_depth: self.lfo_depth,
        })
    }
}

/// Default chime beep, both pads.
pub fn chime_report(hz: u16) -> [u8; 10] {
    Chime::default().report(hz)
}

/// Triton haptic pulse output report.
pub const HAPTIC_PULSE_REPORT: u8 = 0x81;

/// Click pulse, tuned on hardware.
pub const CLICK_PULSE_MICROS: u16 = 50000;

/// Firmware tick command id.
pub const HAPTIC_TICK: u8 = 1;
/// Tick gain at or below: off.
pub const TICK_GAIN_OFF: i8 = -40;
/// Loudest allowed tick gain.
pub const TICK_GAIN_MAX: i8 = 12;
/// Steam's tick gain, our zero.
pub const STEAM_TICK_GAIN_DB: i8 = -7;

/// Firmware gain from Steam-relative setting.
pub fn tick_gain_db(intensity: u8, medium: i8) -> Option<i8> {
    if intensity == 0 || medium <= TICK_GAIN_OFF {
        return None;
    }
    let offset = match intensity {
        1 => -6,
        2 => 0,
        _ => 4,
    };
    Some(
        medium
            .saturating_add(STEAM_TICK_GAIN_DB)
            .saturating_add(offset)
            .clamp(TICK_GAIN_OFF + 1, TICK_GAIN_MAX),
    )
}

/// Firmware tick on one pad.
pub fn tick_report(side: crate::engine::PadSide, gain_db: i8) -> [u8; 4] {
    command_report(side_byte(side), HAPTIC_TICK, gain_db)
}

/// Pulse length per Steam intensity.
pub fn pulse_micros(intensity: u8) -> u16 {
    match intensity {
        0 => 0,
        1 => 100,
        2 => 200,
        3 => 350,
        // Click, tuned on hardware.
        _ => CLICK_PULSE_MICROS,
    }
}

/// Haptic pulse report bytes.
pub fn pulse_report(side: crate::engine::PadSide, on_us: u16, off_us: u16, repeat: u16) -> [u8; 8] {
    let side = side_byte(side);
    let [on0, on1] = on_us.to_le_bytes();
    let [off0, off1] = off_us.to_le_bytes();
    let [rep0, rep1] = repeat.to_le_bytes();
    [HAPTIC_PULSE_REPORT, side, on0, on1, off0, off1, rep0, rep1]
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
