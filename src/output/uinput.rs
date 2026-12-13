//! uinput backend for the virtual pad.

use std::io;
use std::os::fd::{AsRawFd, RawFd};

use evdev::uinput::VirtualDevice;
use evdev::{
    AbsInfo, AbsoluteAxisCode, AttributeSet, BusType, EventSummary, FFEffectCode, FFEffectKind,
    InputEvent, InputId, KeyCode, RelativeAxisCode, UInputCode, UinputAbsSetup,
};

use super::keys::{KEYS, MOUSE_BUTTONS};
use super::{
    DesktopState, PadIdentity, Rumble, RumbleEffects, STICK_MAX, TRIGGER_MAX, VERSION,
    XBOX_BUTTONS, code, xbox_frame,
};
use crate::engine::Output;
use crate::pad::PadState;

/// Effects a game may upload.
const MAX_EFFECTS: u32 = 16;

/// Virtual Xbox 360 pad.
pub struct VirtualPad {
    device: VirtualDevice,
    effects: RumbleEffects,
}

/// Reads must not stall the loop.
fn set_nonblocking(fd: RawFd) -> io::Result<()> {
    // SAFETY: fd is valid and owned.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    // SAFETY: as above.
    if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

impl VirtualPad {
    /// Create the device; needs /dev/uinput.
    pub fn create() -> io::Result<Self> {
        Self::create_as(PadIdentity::Aurelia)
    }

    /// Create with a given identity.
    pub fn create_as(identity: PadIdentity) -> io::Result<Self> {
        let keys: AttributeSet<KeyCode> = XBOX_BUTTONS.iter().map(|&(_, c)| KeyCode(c)).collect();
        let axis = |c, min, max, fuzz, flat| {
            UinputAbsSetup::new(
                AbsoluteAxisCode(c),
                AbsInfo::new(0, min, max, fuzz, flat, 0),
            )
        };
        let stick = |c| axis(c, identity.stick_min(), STICK_MAX, 16, 128);
        let (vendor, product, version) = identity.ids();
        let name = identity.name();
        let mut builder = VirtualDevice::builder()?
            .name(&name)
            .input_id(InputId::new(BusType::BUS_USB, vendor, product, version))
            .with_keys(&keys)?
            .with_ff(&AttributeSet::from_iter([FFEffectCode::FF_RUMBLE]))?
            .with_ff_effects_max(MAX_EFFECTS);
        for c in [code::ABS_X, code::ABS_Y, code::ABS_RX, code::ABS_RY] {
            builder = builder.with_absolute_axis(&stick(c))?;
        }
        for c in [code::ABS_Z, code::ABS_RZ] {
            builder = builder.with_absolute_axis(&axis(c, 0, TRIGGER_MAX, 0, 0))?;
        }
        for c in [code::ABS_HAT0X, code::ABS_HAT0Y] {
            builder = builder.with_absolute_axis(&axis(c, -1, 1, 0, 0))?;
        }
        let device = builder.build()?;
        set_nonblocking(device.as_raw_fd())?;
        Ok(Self {
            device,
            effects: RumbleEffects::default(),
        })
    }

    /// Pad output choice is Windows-only.
    pub fn create_for(
        identity: PadIdentity,
        _output: crate::settings::PadOutput,
    ) -> io::Result<Self> {
        Self::create_as(identity)
    }

    /// Send one frame; kernel drops repeats.
    pub fn send(&mut self, pad: &PadState) -> io::Result<()> {
        let events: Vec<InputEvent> = xbox_frame(pad)
            .into_iter()
            .map(|e| InputEvent::new(e.kind, e.code, e.value))
            .collect();
        self.device.emit(&events)
    }

    /// Handle game rumble; latest request wins.
    pub fn poll_rumble(&mut self) -> io::Result<Option<Rumble>> {
        let events: Vec<InputEvent> = match self.device.fetch_events() {
            Ok(events) => events.collect(),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
            Err(e) => return Err(e),
        };
        let mut latest = None;
        for event in events {
            match event.destructure() {
                EventSummary::UInput(event, UInputCode::UI_FF_UPLOAD, ..) => {
                    let mut upload = self.device.process_ff_upload(event)?;
                    let effect = upload.effect();
                    if let FFEffectKind::Rumble {
                        strong_magnitude,
                        weak_magnitude,
                    } = effect.kind
                    {
                        self.effects.upload(
                            upload.effect_id(),
                            strong_magnitude,
                            weak_magnitude,
                            effect.replay.length,
                        );
                        upload.set_retval(0);
                    } else {
                        upload.set_retval(-libc::EINVAL);
                    }
                }
                EventSummary::UInput(event, UInputCode::UI_FF_ERASE, ..) => {
                    let mut erase = self.device.process_ff_erase(event)?;
                    if let Ok(id) = i16::try_from(erase.effect_id()) {
                        self.effects.erase(id);
                    }
                    erase.set_retval(0);
                }
                EventSummary::ForceFeedback(_, FFEffectCode(id), count) => {
                    let id = i16::try_from(id).unwrap_or(-1);
                    if let Some(r) = self.effects.play(id, count) {
                        latest = Some(r);
                    }
                }
                _ => {}
            }
        }
        Ok(latest)
    }
}

/// Desktop device name shown to apps.
pub const DESKTOP_NAME: &str = "Aurelia Virtual Desktop";

/// Virtual keyboard and mouse.
pub struct VirtualDesktop {
    device: VirtualDevice,
    state: DesktopState,
}

impl VirtualDesktop {
    /// Create the device; needs /dev/uinput.
    pub fn create() -> io::Result<Self> {
        let keys: AttributeSet<KeyCode> = KEYS
            .iter()
            .chain(MOUSE_BUTTONS.iter())
            .map(|&(_, c)| KeyCode(c))
            .collect();
        let axes: AttributeSet<RelativeAxisCode> = [code::REL_X, code::REL_Y, code::REL_WHEEL]
            .into_iter()
            .map(RelativeAxisCode)
            .collect();
        let device = VirtualDevice::builder()?
            .name(DESKTOP_NAME)
            .input_id(InputId::new(BusType::BUS_VIRTUAL, 0, 0, VERSION))
            .with_keys(&keys)?
            .with_relative_axes(&axes)?
            .build()?;
        Ok(Self {
            device,
            state: DesktopState::default(),
        })
    }

    /// Send changes since last frame.
    pub fn send(&mut self, out: &Output) -> io::Result<()> {
        let events: Vec<InputEvent> = self
            .state
            .frame(out)
            .into_iter()
            .map(|e| InputEvent::new(e.kind, e.code, e.value))
            .collect();
        if events.is_empty() {
            return Ok(());
        }
        self.device.emit(&events)
    }
}
