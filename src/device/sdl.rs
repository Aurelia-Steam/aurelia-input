//! SDL3 gamepad backend.

use std::cell::{Cell, OnceCell};
use std::ffi::{CStr, c_char};
use std::time::{Duration, Instant};

use sdl3_sys::error::SDL_GetError;
use sdl3_sys::gamepad::{
    SDL_CloseGamepad, SDL_Gamepad, SDL_GamepadAxis, SDL_GamepadButton, SDL_GamepadHasSensor,
    SDL_GetGamepadAxis, SDL_GetGamepadButton, SDL_GetGamepadName, SDL_GetGamepadPath,
    SDL_GetGamepadProduct, SDL_GetGamepadProductVersion, SDL_GetGamepadSensorData,
    SDL_GetGamepadTouchpadFinger, SDL_GetGamepadVendor, SDL_GetGamepads,
    SDL_GetNumGamepadTouchpads, SDL_OpenGamepad, SDL_RumbleGamepad, SDL_SendGamepadEffect,
    SDL_SetGamepadEventsEnabled, SDL_SetGamepadSensorEnabled, SDL_UpdateGamepads,
};
use sdl3_sys::gamepad::{SDL_GamepadType, SDL_GetGamepadType};
use sdl3_sys::hints::{
    SDL_HINT_GAMECONTROLLER_IGNORE_DEVICES, SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS,
    SDL_HINT_JOYSTICK_HIDAPI_STEAM, SDL_HINT_NO_SIGNAL_HANDLERS, SDL_SetHint,
};
use sdl3_sys::init::{SDL_INIT_GAMEPAD, SDL_Init, SDL_Quit};
use sdl3_sys::joystick::{SDL_JoystickID, SDL_SetJoystickEventsEnabled};
use sdl3_sys::sensor::{SDL_SENSOR_ACCEL, SDL_SENSOR_GYRO, SDL_SensorType};
use sdl3_sys::stdinc::SDL_free;

use super::{
    CLICK_PULSE_MICROS, Change, Chime, ControllerInfo, SDL_BUTTON_COUNT, Sweep, Tone, pad_from_raw,
    pulse_report, sweep_report, tone_report, touch_from_sdl,
};
use crate::engine::{Haptic, PadSide};
use crate::kind::PadKind;
use crate::mode::Mode;
use crate::pad::{Motion, PadState, Touch};

struct Open {
    info: ControllerInfo,
    handle: *mut SDL_Gamepad,
    /// SDL rejected raw pulses once.
    no_pulse: Cell<bool>,
    /// Raw HID beside SDL, for pulses.
    hidraw: OnceCell<Option<RawHid>>,
    /// Pulse playing per side: end, length.
    playing: [Cell<Option<(Instant, u16)>>; 2],
    /// Report due later: when, bytes.
    pending: Cell<Option<(Instant, Vec<u8>)>>,
}

/// All controllers SDL can see.
pub struct Controllers {
    open: Vec<Open>,
    chime: Chime,
    click_micros: u16,
    /// Medium tick gain, left/right.
    tick_gain: [i8; 2],
}

/// SDL's last error message.
pub fn sdl_error() -> String {
    // SAFETY: SDL returns a valid string.
    unsafe { text(SDL_GetError()) }
}

/// SAFETY: ptr is null or NUL-terminated.
unsafe fn text(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    // SAFETY: caller guarantees termination.
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

/// Triton ids, SDL hint syntax.
const TRITON_IDS: &std::ffi::CStr = c"0x28DE/0x1302,0x28DE/0x1303,0x28DE/0x1304,0x28DE/0x1305";

impl Controllers {
    /// SDL that leaves Tritons alone.
    pub fn init_without_triton() -> Result<Self, String> {
        // SAFETY: hints before init, main thread.
        unsafe {
            // Never open their hidraw nodes.
            SDL_SetHint(SDL_HINT_GAMECONTROLLER_IGNORE_DEVICES, TRITON_IDS.as_ptr());
            SDL_SetHint(SDL_HINT_JOYSTICK_HIDAPI_STEAM, c"0".as_ptr());
        }
        Self::init()
    }

    /// Start SDL's gamepad subsystem.
    pub fn init() -> Result<Self, String> {
        // SAFETY: plain SDL calls, main thread.
        unsafe {
            // No window, still want input.
            SDL_SetHint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1".as_ptr());
            // Leave Ctrl+C to the host.
            SDL_SetHint(SDL_HINT_NO_SIGNAL_HANDLERS, c"1".as_ptr());
            #[cfg(windows)]
            {
                use sdl3_sys::hints::{
                    SDL_HINT_JOYSTICK_DIRECTINPUT, SDL_HINT_JOYSTICK_GAMEINPUT,
                    SDL_HINT_JOYSTICK_RAWINPUT, SDL_HINT_JOYSTICK_WGI, SDL_HINT_XINPUT_ENABLED,
                };
                // HIDAPI only: our ViGEm pads
                // are XInput and must not loop.
                for hint in [
                    SDL_HINT_XINPUT_ENABLED,
                    SDL_HINT_JOYSTICK_RAWINPUT,
                    SDL_HINT_JOYSTICK_WGI,
                    SDL_HINT_JOYSTICK_DIRECTINPUT,
                    SDL_HINT_JOYSTICK_GAMEINPUT,
                ] {
                    SDL_SetHint(hint, c"0".as_ptr());
                }
            }
            if !SDL_Init(SDL_INIT_GAMEPAD) {
                return Err(sdl_error());
            }
            // We poll; no event queue.
            SDL_SetJoystickEventsEnabled(false);
            SDL_SetGamepadEventsEnabled(false);
        }
        Ok(Self {
            open: Vec::new(),
            chime: Chime::default(),
            click_micros: CLICK_PULSE_MICROS,
            tick_gain: [0; 2],
        })
    }

    /// Refresh devices and their state.
    pub fn update(&mut self) -> Vec<Change> {
        let now = Instant::now();
        for open in &self.open {
            match open.pending.take() {
                Some((due, report)) if now >= due => {
                    open.send_effect(&report);
                }
                later => open.pending.set(later),
            }
        }
        let mut changes = Vec::new();
        let ids = present_ids();
        self.open.retain(|o| {
            let keep = ids.contains(&o.info.id);
            if !keep {
                // SAFETY: handle came from SDL_OpenGamepad.
                unsafe { SDL_CloseGamepad(o.handle) };
                changes.push(Change::Removed(o.info.id));
            }
            keep
        });
        for id in ids {
            if self.open.iter().any(|o| o.info.id == id) {
                continue;
            }
            // SAFETY: id from SDL_GetGamepads.
            let handle = unsafe { SDL_OpenGamepad(SDL_JoystickID(id)) };
            if handle.is_null() {
                continue;
            }
            // SAFETY: handle is open.
            let info = unsafe {
                let vendor = SDL_GetGamepadVendor(handle);
                let product = SDL_GetGamepadProduct(handle);
                ControllerInfo {
                    id,
                    name: text(SDL_GetGamepadName(handle)),
                    vendor,
                    product,
                    version: SDL_GetGamepadProductVersion(handle),
                    path: text(SDL_GetGamepadPath(handle)),
                    touchpads: SDL_GetNumGamepadTouchpads(handle),
                    motion: enable(handle, SDL_SENSOR_GYRO) & enable(handle, SDL_SENSOR_ACCEL),
                    kind: kind_of(vendor, product, SDL_GetGamepadType(handle)),
                }
            };
            changes.push(Change::Added(info.clone()));
            self.open.push(Open {
                info,
                handle,
                no_pulse: Cell::new(false),
                hidraw: OnceCell::new(),
                playing: Default::default(),
                pending: Cell::new(None),
            });
        }
        changes
    }

    pub fn list(&self) -> impl Iterator<Item = &ControllerInfo> {
        self.open.iter().map(|o| &o.info)
    }

    /// Current state of one controller.
    pub fn state(&self, id: u32) -> Option<PadState> {
        let open = self.open.iter().find(|o| o.info.id == id)?;
        let handle = open.handle;
        // SAFETY: handle stays open here.
        let pressed = |code| unsafe { SDL_GetGamepadButton(handle, SDL_GamepadButton(code)) };
        // SAFETY: handle stays open here.
        let read = |code| unsafe { SDL_GetGamepadAxis(handle, SDL_GamepadAxis(code)) };
        let mut pad = pad_from_raw(pressed, read);
        // Assumed: touchpad 0 is left.
        pad.left_pad = finger(handle, 0);
        pad.right_pad = finger(handle, 1);
        if open.info.motion {
            pad.motion = Some(Motion {
                gyro: sensor(handle, SDL_SENSOR_GYRO),
                accel: sensor(handle, SDL_SENSOR_ACCEL),
            });
        }
        Some(pad)
    }

    /// Pressed SDL button codes, unmapped.
    pub fn raw_buttons(&self, id: u32) -> Vec<i32> {
        let Some(open) = self.open.iter().find(|o| o.info.id == id) else {
            return Vec::new();
        };
        (0..SDL_BUTTON_COUNT)
            // SAFETY: handle stays open here.
            .filter(|&c| unsafe { SDL_GetGamepadButton(open.handle, SDL_GamepadButton(c)) })
            .collect()
    }

    /// Mode switch sound from settings.
    pub fn set_chime(&mut self, chime: Chime) {
        self.chime = chime;
    }

    /// Trackpad click pulse length.
    pub fn set_click_micros(&mut self, micros: u16) {
        self.click_micros = micros;
    }

    /// Per-side medium tick gain, dB.
    pub fn set_tick_gain(&mut self, left: i8, right: i8) {
        self.tick_gain = [left, right];
    }

    /// Trackpad haptic tick, Steam intensity.
    pub fn haptic(&self, id: u32, haptic: Haptic) -> bool {
        if haptic.intensity >= crate::engine::CLICK_HAPTIC_INTENSITY {
            let on = self.click_micros;
            return on != 0 && self.pulse(id, haptic.side, on, 0, 1);
        }
        let medium = self.tick_gain[haptic.side as usize];
        let Some(gain) = crate::device::tick_gain_db(haptic.intensity, medium) else {
            return false;
        };
        let Some(open) = self.open.iter().find(|o| o.info.id == id) else {
            return false;
        };
        // Never cut a playing click.
        let slot = &open.playing[haptic.side as usize];
        if slot.get().is_some_and(|(end, _)| Instant::now() < end) {
            return false;
        }
        open.send_effect(&crate::device::tick_report(haptic.side, gain))
    }

    /// Raw trackpad pulse, microseconds.
    pub fn pulse(&self, id: u32, side: PadSide, on_us: u16, off_us: u16, repeat: u16) -> bool {
        let Some(open) = self.open.iter().find(|o| o.info.id == id) else {
            return false;
        };
        // Keep longer pulses from being cut.
        let slot = &open.playing[side as usize];
        let now = Instant::now();
        if slot
            .get()
            .is_some_and(|(end, length)| now < end && on_us < length)
        {
            return false;
        }
        let cycle = u64::from(on_us) + u64::from(off_us);
        let end = now + Duration::from_micros(cycle * u64::from(repeat.max(1)));
        slot.set(Some((end, on_us)));
        open.send_effect(&pulse_report(side, on_us, off_us, repeat))
    }

    /// Click, then a mode beep.
    pub fn mode_chime(&self, id: u32, mode: Mode) -> bool {
        let chime = self.chime;
        let Some(open) = self.open.iter().find(|o| o.info.id == id) else {
            return false;
        };
        if !chime.enabled {
            return false;
        }
        if !open.info.kind.takes_triton_reports() {
            // Short rumble stands in.
            // SAFETY: handle stays open here.
            return unsafe { SDL_RumbleGamepad(open.handle, 0, 0x6000, 60) };
        }
        let left = self.pulse(id, PadSide::Left, chime.click_micros, 0, 1);
        let right = self.pulse(id, PadSide::Right, chime.click_micros, 0, 1);
        let due = Instant::now() + Duration::from_millis(chime.gap_ms.into());
        let report = chime.report(chime.hz(mode));
        open.pending.set(Some((due, report.to_vec())));
        left || right
    }

    /// Any output report, sent now.
    pub fn send_report(&self, id: u32, report: &[u8]) -> bool {
        self.open
            .iter()
            .find(|o| o.info.id == id)
            .is_some_and(|open| open.send_effect(report))
    }

    /// Steam button brightness, 0 to 100.
    pub fn set_led_brightness(&self, id: u32, percent: u8) -> bool {
        let report = crate::device::settings_report(&[(
            crate::device::SETTING_LED_USER_BRIGHTNESS,
            percent.min(100).into(),
        )]);
        self.open
            .iter()
            .find(|o| o.info.id == id)
            .is_some_and(|open| open.send_feature(&report))
    }

    /// Raw report, optional click first.
    pub fn play_after_click(&self, id: u32, click_micros: u16, gap_ms: u16, report: &[u8]) -> bool {
        let Some(open) = self.open.iter().find(|o| o.info.id == id) else {
            return false;
        };
        if click_micros == 0 {
            return open.send_effect(report);
        }
        self.pulse(id, PadSide::Left, click_micros, 0, 1);
        self.pulse(id, PadSide::Right, click_micros, 0, 1);
        let due = Instant::now() + Duration::from_millis(gap_ms.into());
        open.pending.set(Some((due, report.to_vec())));
        true
    }

    /// Steady tone on both pads.
    pub fn tone(&self, id: u32, tone: Tone) -> bool {
        self.open
            .iter()
            .find(|o| o.info.id == id)
            .is_some_and(|open| open.send_effect(&tone_report(tone)))
    }

    /// Audible sweep on one pad.
    pub fn sweep(&self, id: u32, sweep: Sweep) -> bool {
        self.open
            .iter()
            .find(|o| o.info.id == id)
            .is_some_and(|open| open.send_effect(&sweep_report(sweep)))
    }

    /// Rumble both motors, 0 to 1.
    pub fn rumble(&self, id: u32, low: f32, high: f32, ms: u32) -> bool {
        let Some(open) = self.open.iter().find(|o| o.info.id == id) else {
            return false;
        };
        let level = |v: f32| (v.clamp(0.0, 1.0) * f32::from(u16::MAX)) as u16;
        // SAFETY: handle stays open here.
        unsafe { SDL_RumbleGamepad(open.handle, level(low), level(high), ms) }
    }
}

impl Open {
    /// SDL first, then hid-steam.
    fn send_effect(&self, report: &[u8]) -> bool {
        // Valve reports confuse other pads.
        if !self.info.kind.takes_triton_reports() {
            return false;
        }
        if !self.no_pulse.get() {
            // SAFETY: handle open; buffer outlives call.
            let sent = unsafe {
                SDL_SendGamepadEffect(self.handle, report.as_ptr().cast(), report.len() as i32)
            };
            if sent {
                return true;
            }
            // SDL 3.4 lacks Triton haptics.
            self.no_pulse.set(true);
        }
        self.hidraw_write(report)
    }

    /// 64-byte feature report, SDL first.
    fn send_feature(&self, report: &[u8]) -> bool {
        if !self.info.kind.takes_triton_reports() {
            return false;
        }
        // SAFETY: handle open; buffer outlives call.
        let sent = unsafe {
            SDL_SendGamepadEffect(self.handle, report.as_ptr().cast(), report.len() as i32)
        };
        sent || self.hidraw_feature(report)
    }

    /// Feature report on the raw node.
    fn hidraw_feature(&self, report: &[u8]) -> bool {
        self.raw().is_some_and(|raw| raw.feature(report))
    }

    /// Output report on the raw node.
    fn hidraw_write(&self, report: &[u8]) -> bool {
        self.raw().is_some_and(|raw| raw.write(report))
    }

    fn raw(&self) -> Option<&RawHid> {
        self.hidraw
            .get_or_init(|| RawHid::open(&self.info.path))
            .as_ref()
    }
}

/// hid-steam's hidraw node.
#[cfg(target_os = "linux")]
struct RawHid(std::fs::File);

#[cfg(target_os = "linux")]
impl RawHid {
    fn open(path: &str) -> Option<Self> {
        if !path.starts_with("/dev/hidraw") {
            return None;
        }
        let file = std::fs::OpenOptions::new().write(true).open(path).ok()?;
        Some(Self(file))
    }

    /// Write a report through hid-steam.
    fn write(&self, report: &[u8]) -> bool {
        use std::io::Write;
        (&self.0).write_all(report).is_ok()
    }

    /// HIDIOCSFEATURE on the hidraw node.
    fn feature(&self, report: &[u8]) -> bool {
        use std::os::fd::AsRawFd;
        // _IOC(READ|WRITE, 'H', 6, len).
        let request = (3u64 << 30) | ((report.len() as u64) << 16) | (u64::from(b'H') << 8) | 6;
        // SAFETY: fd open; buffer is report.len().
        let rc = unsafe { libc::ioctl(self.0.as_raw_fd(), request as _, report.as_ptr()) };
        rc >= 0
    }
}

/// SDL's own HID handle, same path.
///
/// Windows shares HID handles, so
/// this opens beside SDL's driver.
#[cfg(not(target_os = "linux"))]
struct RawHid(*mut sdl3_sys::hidapi::SDL_hid_device);

#[cfg(not(target_os = "linux"))]
impl RawHid {
    fn open(path: &str) -> Option<Self> {
        let path = std::ffi::CString::new(path).ok()?;
        if path.is_empty() {
            return None;
        }
        // SAFETY: NUL-terminated path.
        let dev = unsafe { sdl3_sys::hidapi::SDL_hid_open_path(path.as_ptr()) };
        (!dev.is_null()).then_some(Self(dev))
    }

    fn write(&self, report: &[u8]) -> bool {
        // SAFETY: device open; buffer outlives call.
        unsafe { sdl3_sys::hidapi::SDL_hid_write(self.0, report.as_ptr(), report.len()) > 0 }
    }

    fn feature(&self, report: &[u8]) -> bool {
        // SAFETY: device open; buffer outlives call.
        unsafe {
            sdl3_sys::hidapi::SDL_hid_send_feature_report(self.0, report.as_ptr(), report.len()) > 0
        }
    }
}

#[cfg(not(target_os = "linux"))]
impl Drop for RawHid {
    fn drop(&mut self) {
        // SAFETY: opened by SDL_hid_open_path.
        unsafe { sdl3_sys::hidapi::SDL_hid_close(self.0) };
    }
}

/// Family from ids and SDL type.
fn kind_of(vendor: u16, product: u16, kind: SDL_GamepadType) -> PadKind {
    if PadKind::is_triton(vendor, product) {
        return PadKind::SteamController;
    }
    match kind {
        SDL_GamepadType::XBOX360 => PadKind::Xbox360,
        SDL_GamepadType::NINTENDO_SWITCH_JOYCON_LEFT => PadKind::JoyConLeft,
        SDL_GamepadType::NINTENDO_SWITCH_JOYCON_RIGHT => PadKind::JoyConRight,
        SDL_GamepadType::NINTENDO_SWITCH_JOYCON_PAIR => PadKind::JoyConPair,
        _ => PadKind::Other,
    }
}

/// Turn a sensor on if present.
fn enable(handle: *mut SDL_Gamepad, kind: SDL_SensorType) -> bool {
    // SAFETY: handle is open.
    unsafe { SDL_GamepadHasSensor(handle, kind) && SDL_SetGamepadSensorEnabled(handle, kind, true) }
}

fn sensor(handle: *mut SDL_Gamepad, kind: SDL_SensorType) -> [f32; 3] {
    let mut data = [0.0; 3];
    // SAFETY: buffer holds three floats.
    unsafe { SDL_GetGamepadSensorData(handle, kind, data.as_mut_ptr(), 3) };
    data
}

/// First finger on one touchpad.
fn finger(handle: *mut SDL_Gamepad, pad: i32) -> Touch {
    let (mut down, mut x, mut y, mut pressure) = (false, 0.0, 0.0, 0.0);
    // SAFETY: handle open; out pointers valid.
    let ok = unsafe {
        SDL_GetGamepadTouchpadFinger(handle, pad, 0, &mut down, &mut x, &mut y, &mut pressure)
    };
    if ok {
        touch_from_sdl(down, x, y)
    } else {
        Touch::default()
    }
}

/// Polls SDL; returns connected ids.
fn present_ids() -> Vec<u32> {
    // SAFETY: list freed after copying.
    unsafe {
        SDL_UpdateGamepads();
        let mut count = 0;
        let list = SDL_GetGamepads(&mut count);
        if list.is_null() {
            return Vec::new();
        }
        let len = usize::try_from(count).unwrap_or(0);
        let ids = std::slice::from_raw_parts(list, len)
            .iter()
            .map(|id| id.0)
            .collect();
        SDL_free(list.cast());
        ids
    }
}

impl Drop for Controllers {
    fn drop(&mut self) {
        // SAFETY: handles are open; SDL inited.
        unsafe {
            for o in &self.open {
                SDL_CloseGamepad(o.handle);
            }
            // Raw HID handles before SDL goes.
            self.open.clear();
            SDL_Quit();
        }
    }
}
