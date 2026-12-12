//! Controller backends behind one API.

use crate::device::{Change, Chime, ControllerInfo, Controllers, EvdevControllers};
use crate::engine::{Haptic, PadSide};
use crate::mode::Mode;
use crate::pad::PadState;
use crate::settings::InputBackend;

/// SDL, or hid-steam plus SDL.
pub struct Pads {
    backend: InputBackend,
    /// Other pads; Tritons too with sdl.
    sdl: Option<Controllers>,
    /// Tritons, evdev backend only.
    evdev: Option<EvdevControllers>,
}

impl Pads {
    /// Chosen once, at daemon start.
    pub fn init(backend: InputBackend) -> Result<Self, String> {
        match backend {
            InputBackend::Sdl => Ok(Self {
                backend,
                sdl: Some(Controllers::init()?),
                evdev: None,
            }),
            InputBackend::Evdev => {
                // SDL must not touch Tritons.
                let sdl = Controllers::init_without_triton()
                    .inspect_err(|e| eprintln!("aurelia-input: SDL unavailable: {e}"))
                    .ok();
                Ok(Self {
                    backend,
                    sdl,
                    evdev: Some(EvdevControllers::init()?),
                })
            }
        }
    }

    pub fn backend(&self) -> InputBackend {
        self.backend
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

    pub fn set_pad_strength(&mut self, left: u16, right: u16) {
        if let Some(sdl) = self.sdl.as_mut() {
            sdl.set_pad_strength(left, right);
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
