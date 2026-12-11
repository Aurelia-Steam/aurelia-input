//! uinput backend for the virtual pad.

use std::io;

use evdev::uinput::VirtualDevice;
use evdev::{
    AbsInfo, AbsoluteAxisCode, AttributeSet, BusType, InputEvent, InputId, KeyCode, UinputAbsSetup,
};

use super::{
    PRODUCT, STICK_MAX, STICK_MIN, TRIGGER_MAX, VENDOR, VERSION, XBOX_BUTTONS, code, xbox_frame,
};
use crate::pad::PadState;

/// Device name shown to apps.
pub const NAME: &str = "Aurelia Virtual Gamepad";

/// Virtual Xbox 360 pad.
pub struct VirtualPad {
    device: VirtualDevice,
}

impl VirtualPad {
    /// Create the device; needs /dev/uinput.
    pub fn create() -> io::Result<Self> {
        let keys: AttributeSet<KeyCode> = XBOX_BUTTONS.iter().map(|&(_, c)| KeyCode(c)).collect();
        let axis = |c, min, max, fuzz, flat| {
            UinputAbsSetup::new(
                AbsoluteAxisCode(c),
                AbsInfo::new(0, min, max, fuzz, flat, 0),
            )
        };
        let stick = |c| axis(c, STICK_MIN, STICK_MAX, 16, 128);
        let mut builder = VirtualDevice::builder()?
            .name(NAME)
            .input_id(InputId::new(BusType::BUS_USB, VENDOR, PRODUCT, VERSION))
            .with_keys(&keys)?;
        for c in [code::ABS_X, code::ABS_Y, code::ABS_RX, code::ABS_RY] {
            builder = builder.with_absolute_axis(&stick(c))?;
        }
        for c in [code::ABS_Z, code::ABS_RZ] {
            builder = builder.with_absolute_axis(&axis(c, 0, TRIGGER_MAX, 0, 0))?;
        }
        for c in [code::ABS_HAT0X, code::ABS_HAT0Y] {
            builder = builder.with_absolute_axis(&axis(c, -1, 1, 0, 0))?;
        }
        Ok(Self {
            device: builder.build()?,
        })
    }

    /// Send one frame; kernel drops repeats.
    pub fn send(&mut self, pad: &PadState) -> io::Result<()> {
        let events: Vec<InputEvent> = xbox_frame(pad)
            .into_iter()
            .map(|e| InputEvent::new(e.kind, e.code, e.value))
            .collect();
        self.device.emit(&events)
    }
}
