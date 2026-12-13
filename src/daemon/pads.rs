//! Controller backends behind one API.

#[cfg(target_os = "linux")]
use crate::device::EvdevControllers;
use crate::device::{Change, Chime, ControllerInfo, Controllers};
use crate::engine::{Haptic, PadSide};
use crate::mode::Mode;
use crate::pad::PadState;
use crate::settings::InputBackend;

#[cfg(target_os = "linux")]
use super::hold::HidrawHold;

/// Stand-ins off Linux; never built.
#[cfg(not(target_os = "linux"))]
mod stubs {
    use crate::device::{Change, ControllerInfo};
    use crate::pad::PadState;

    pub enum EvdevControllers {}

    impl EvdevControllers {
        pub fn update(&mut self) -> Vec<Change> {
            match *self {}
        }
        pub fn list(&self) -> std::iter::Empty<&ControllerInfo> {
            match *self {}
        }
        pub fn state(&self, _: u32) -> Option<PadState> {
            match *self {}
        }
        pub fn rumble(&mut self, _: u32, _: f32, _: f32, _: u32) -> bool {
            match *self {}
        }
    }

    pub enum HidrawHold {}

    impl HidrawHold {
        pub fn refresh(&mut self) {
            match *self {}
        }
        pub fn held(&self) -> std::iter::Empty<&std::path::Path> {
            match *self {}
        }
    }
}
#[cfg(not(target_os = "linux"))]
use stubs::{EvdevControllers, HidrawHold};

/// SDL, or hid-steam plus SDL.
pub struct Pads {
    backend: InputBackend,
    /// Other pads; Tritons too with sdl.
    sdl: Option<Controllers>,
    /// Tritons, evdev backend only.
    evdev: Option<EvdevControllers>,
    /// Puck interfaces, steam backend only.
    hold: Option<HidrawHold>,
}

impl Pads {
    /// Chosen once, at daemon start.
    pub fn init(backend: InputBackend) -> Result<Self, String> {
        match backend {
            InputBackend::Sdl => Ok(Self {
                backend,
                sdl: Some(Controllers::init()?),
                evdev: None,
                hold: None,
            }),
            #[cfg(target_os = "linux")]
            InputBackend::Steam => Ok(Self {
                backend,
                sdl: Some(Controllers::init()?),
                evdev: None,
                hold: Some(HidrawHold::default()),
            }),
            #[cfg(target_os = "linux")]
            InputBackend::Evdev => {
                // SDL must not touch Tritons.
                let sdl = Controllers::init_without_triton()
                    .inspect_err(|e| eprintln!("aurelia-input: SDL unavailable: {e}"))
                    .ok();
                Ok(Self {
                    backend,
                    sdl,
                    evdev: Some(EvdevControllers::init()?),
                    hold: None,
                })
            }
            // hid-steam is Linux; SDL reads all.
            #[cfg(not(target_os = "linux"))]
            InputBackend::Steam | InputBackend::Evdev => {
                eprintln!("aurelia-input: {backend:?} backend is Linux only; using SDL");
                Ok(Self {
                    backend: InputBackend::Sdl,
                    sdl: Some(Controllers::init()?),
                    evdev: None,
                    hold: None,
                })
            }
        }
    }

    pub fn backend(&self) -> InputBackend {
        self.backend
    }

    /// Virtual pad identity for this backend.
    pub fn pad_identity(&self, index: u8) -> crate::output::PadIdentity {
        match self.backend {
            InputBackend::Steam => crate::output::PadIdentity::Steam(index),
            _ => crate::output::PadIdentity::Aurelia,
        }
    }

    /// Hidraw nodes held, steam backend.
    pub fn held(&self) -> Vec<String> {
        self.hold
            .iter()
            .flat_map(|h| h.held())
            .map(|p| p.display().to_string())
            .collect()
    }

    fn on_evdev(&self, id: u32) -> bool {
        self.evdev
            .as_ref()
            .is_some_and(|e| e.list().any(|c| c.id == id))
    }

    /// SDL backend for this id.
    fn sdl_for(&self, id: u32) -> Option<&Controllers> {
        if self.on_evdev(id) {
            None
        } else {
            self.sdl.as_ref()
        }
    }

    pub fn update(&mut self) -> Vec<Change> {
        let mut changes = Vec::new();
        if let Some(hold) = self.hold.as_mut() {
            hold.refresh();
        }
        if let Some(evdev) = self.evdev.as_mut() {
            changes.extend(evdev.update());
        }
        if let Some(sdl) = self.sdl.as_mut() {
            changes.extend(sdl.update());
        }
        changes
    }

    pub fn list(&self) -> impl Iterator<Item = &ControllerInfo> {
        let evdev = self.evdev.iter().flat_map(|e| e.list());
        let sdl = self.sdl.iter().flat_map(|s| s.list());
        evdev.chain(sdl)
    }

    pub fn state(&self, id: u32) -> Option<PadState> {
        match &self.evdev {
            Some(e) if self.on_evdev(id) => e.state(id),
            _ => self.sdl.as_ref()?.state(id),
        }
    }

    pub fn set_chime(&mut self, chime: Chime) {
        if let Some(sdl) = self.sdl.as_mut() {
            sdl.set_chime(chime);
        }
    }

    pub fn set_click_micros(&mut self, micros: u16) {
        if let Some(sdl) = self.sdl.as_mut() {
            sdl.set_click_micros(micros);
        }
    }

    pub fn set_tick_gain(&mut self, left: i8, right: i8) {
        if let Some(sdl) = self.sdl.as_mut() {
            sdl.set_tick_gain(left, right);
        }
    }

    pub fn rumble(&mut self, id: u32, low: f32, high: f32, ms: u32) -> bool {
        if self.on_evdev(id) {
            return self
                .evdev
                .as_mut()
                .is_some_and(|e| e.rumble(id, low, high, ms));
        }
        self.sdl
            .as_ref()
            .is_some_and(|s| s.rumble(id, low, high, ms))
    }

    // Raw reports need hidraw: SDL only.

    pub fn haptic(&self, id: u32, haptic: Haptic) -> bool {
        self.sdl_for(id).is_some_and(|s| s.haptic(id, haptic))
    }

    pub fn pulse(&self, id: u32, side: PadSide, on_us: u16, off_us: u16, repeat: u16) -> bool {
        self.sdl_for(id)
            .is_some_and(|s| s.pulse(id, side, on_us, off_us, repeat))
    }

    pub fn mode_chime(&self, id: u32, mode: Mode) -> bool {
        self.sdl_for(id).is_some_and(|s| s.mode_chime(id, mode))
    }

    pub fn send_report(&self, id: u32, report: &[u8]) -> bool {
        self.sdl_for(id).is_some_and(|s| s.send_report(id, report))
    }

    pub fn set_led_brightness(&self, id: u32, percent: u8) -> bool {
        self.sdl_for(id)
            .is_some_and(|s| s.set_led_brightness(id, percent))
    }

    pub fn play_after_click(&self, id: u32, click_micros: u16, gap_ms: u16, report: &[u8]) -> bool {
        self.sdl_for(id)
            .is_some_and(|s| s.play_after_click(id, click_micros, gap_ms, report))
    }
}
