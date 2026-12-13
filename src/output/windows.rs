//! Windows backend: ViGEmBus or VIIPER pad,
//! SendInput for keyboard and mouse.

use std::io;
use std::sync::mpsc::{self, Receiver};

use vigem_client::{Client, TargetId, XButtons, XGamepad, Xbox360Wired};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
    MapVirtualKeyW, SendInput,
};

use super::viiper::ViiperPad;
use super::{DesktopState, PadIdentity, Rumble, STICK_MAX, TRIGGER_MAX, code};
use crate::engine::Output;
use crate::pad::{Button, PadState};
use crate::settings::PadOutput;

/// PadState buttons as XInput bits.
const XBOX_BITS: [(Button, u16); 15] = [
    (Button::A, XButtons::A),
    (Button::B, XButtons::B),
    (Button::X, XButtons::X),
    (Button::Y, XButtons::Y),
    (Button::LeftBumper, XButtons::LB),
    (Button::RightBumper, XButtons::RB),
    (Button::Back, XButtons::BACK),
    (Button::Start, XButtons::START),
    (Button::Guide, XButtons::GUIDE),
    (Button::LeftStick, XButtons::LTHUMB),
    (Button::RightStick, XButtons::RTHUMB),
    (Button::DpadUp, XButtons::UP),
    (Button::DpadDown, XButtons::DOWN),
    (Button::DpadLeft, XButtons::LEFT),
    (Button::DpadRight, XButtons::RIGHT),
];

fn stick(v: f32) -> i16 {
    (v.clamp(-1.0, 1.0) * STICK_MAX as f32).round() as i16
}

fn trigger(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * TRIGGER_MAX as f32).round() as u8
}

/// PadState as an XInput report.
pub fn xinput_report(pad: &PadState) -> XGamepad {
    let raw = XBOX_BITS
        .iter()
        .filter(|&&(b, _)| pad.pressed(b))
        .fold(0, |acc, &(_, bit)| acc | bit);
    // XInput Y grows upward, like ours.
    XGamepad {
        buttons: XButtons { raw },
        left_trigger: trigger(pad.left_trigger),
        right_trigger: trigger(pad.right_trigger),
        thumb_lx: stick(pad.left_stick.x),
        thumb_ly: stick(pad.left_stick.y),
        thumb_rx: stick(pad.right_stick.x),
        thumb_ry: stick(pad.right_stick.y),
    }
}

/// XInput motor bytes as Rumble.
pub fn rumble_from_xinput(large: u8, small: u8) -> Rumble {
    if large == 0 && small == 0 {
        return Rumble::STOP;
    }
    // XInput has no duration.
    Rumble {
        low: f32::from(large) / 255.0,
        high: f32::from(small) / 255.0,
        ms: u32::MAX,
    }
}

/// ViGEm error, with the failing step.
fn vigem_error(step: &'static str) -> impl Fn(vigem_client::Error) -> io::Error {
    move |e| {
        let hint = match e {
            vigem_client::Error::BusNotFound => ": install ViGEmBus",
            _ => "",
        };
        io::Error::other(format!("ViGEmBus {step}: {e}{hint}"))
    }
}

/// Virtual Xbox 360 pad, either driver.
pub enum VirtualPad {
    Vigem(VigemPad),
    Viiper(ViiperPad),
}

impl VirtualPad {
    /// Plug in a pad; needs ViGEmBus.
    pub fn create() -> io::Result<Self> {
        Self::create_as(PadIdentity::Aurelia)
    }

    /// XInput pads have one identity.
    pub fn create_as(identity: PadIdentity) -> io::Result<Self> {
        Self::create_for(identity, PadOutput::Vigem)
    }

    /// Plug in through the chosen driver.
    pub fn create_for(_identity: PadIdentity, output: PadOutput) -> io::Result<Self> {
        match output {
            PadOutput::Vigem => VigemPad::create().map(Self::Vigem),
            // Attaches in the background.
            PadOutput::Viiper => Ok(Self::Viiper(ViiperPad::create())),
        }
    }

    pub fn send(&mut self, pad: &PadState) -> io::Result<()> {
        match self {
            Self::Vigem(p) => p.send(pad),
            Self::Viiper(p) => p.send(pad),
        }
    }

    pub fn poll_rumble(&mut self) -> io::Result<Option<Rumble>> {
        match self {
            Self::Vigem(p) => p.poll_rumble(),
            Self::Viiper(p) => Ok(p.poll_rumble()),
        }
    }
}

/// Pad on ViGEmBus.
pub struct VigemPad {
    target: Xbox360Wired<Client>,
    last: Option<XGamepad>,
    rumble: Receiver<Rumble>,
}

impl VigemPad {
    fn create() -> io::Result<Self> {
        // The bus sometimes refuses once.
        let mut tries = 3;
        loop {
            match Self::plug() {
                Err(e) if tries > 1 => {
                    eprintln!("aurelia-input: {e}; retrying");
                    tries -= 1;
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
                result => return result,
            }
        }
    }

    fn plug() -> io::Result<Self> {
        let client = Client::connect().map_err(vigem_error("connect"))?;
        let mut target = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
        target.plugin().map_err(vigem_error("plugin"))?;
        target.wait_ready().map_err(vigem_error("wait ready"))?;
        let (tx, rumble) = mpsc::channel();
        // Ends when the target unplugs.
        target
            .request_notification()
            .map_err(vigem_error("rumble"))?
            .spawn_thread(move |_, n| {
                let _ = tx.send(rumble_from_xinput(n.large_motor, n.small_motor));
            });
        Ok(Self {
            target,
            last: None,
            rumble,
        })
    }

    /// Send one frame if it changed.
    pub fn send(&mut self, pad: &PadState) -> io::Result<()> {
        let report = xinput_report(pad);
        if self.last == Some(report) {
            return Ok(());
        }
        self.target.update(&report).map_err(vigem_error("update"))?;
        self.last = Some(report);
        Ok(())
    }

    /// Game rumble; latest request wins.
    pub fn poll_rumble(&mut self) -> io::Result<Option<Rumble>> {
        Ok(self.rumble.try_iter().last())
    }
}

/// How SendInput names one key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinKey {
    /// Set 1 scancode, E0 flag.
    Scan(u16, bool),
    /// Virtual key, e.g. media.
    Vk(u16, bool),
}

/// Linux KEY_* to a Windows key.
pub fn win_key(linux: u16) -> Option<WinKey> {
    use WinKey::{Scan, Vk};
    Some(match linux {
        // NumLock as scancode reads as Pause.
        69 => Vk(0x90, true),
        // KEY_ESC..KEY_KPDOT match set 1.
        1..=83 => Scan(linux, false),
        87 => Scan(0x57, false), // F11
        88 => Scan(0x58, false), // F12
        96 => Scan(0x1c, true),  // KP enter
        97 => Scan(0x1d, true),  // right ctrl
        98 => Scan(0x35, true),  // KP slash
        99 => Scan(0x37, true),  // print screen
        100 => Scan(0x38, true), // right alt
        102 => Scan(0x47, true), // home
        103 => Scan(0x48, true), // up
        104 => Scan(0x49, true), // page up
        105 => Scan(0x4b, true), // left
        106 => Scan(0x4d, true), // right
        107 => Scan(0x4f, true), // end
        108 => Scan(0x50, true), // down
        109 => Scan(0x51, true), // page down
        110 => Scan(0x52, true), // insert
        111 => Scan(0x53, true), // delete
        125 => Scan(0x5b, true), // left win
        126 => Scan(0x5c, true), // right win
        113 => Vk(0xad, true),   // mute
        114 => Vk(0xae, true),   // volume down
        115 => Vk(0xaf, true),   // volume up
        163 => Vk(0xb0, true),   // next track
        165 => Vk(0xb1, true),   // previous track
        166 => Vk(0xb2, true),   // stop
        164 => Vk(0xb3, true),   // play/pause
        // F13..F24 to VK_F13..VK_F24.
        183..=194 => Vk(0x7c + (linux - 183), false),
        _ => return None,
    })
}

/// Mouse button: down flag, up flag, data.
fn mouse_flags(linux: u16) -> Option<(u32, u32, u32)> {
    // XBUTTON1 = 1, XBUTTON2 = 2.
    Some(match linux {
        0x110 => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
        0x111 => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
        0x112 => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        0x113 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
        0x114 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
        _ => return None,
    })
}

/// One wheel notch.
const WHEEL_DELTA: i32 = 120;

fn mouse_input(dx: i32, dy: i32, data: u32, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn key_input(key: WinKey, down: bool) -> INPUT {
    let up = if down { 0 } else { KEYEVENTF_KEYUP };
    let ext = |e: bool| if e { KEYEVENTF_EXTENDEDKEY } else { 0 };
    let (vk, scan, flags) = match key {
        WinKey::Scan(scan, e) => (0, scan, KEYEVENTF_SCANCODE | ext(e)),
        WinKey::Vk(vk, e) => {
            // SAFETY: pure lookup.
            let scan = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) } as u16;
            (vk, scan, ext(e))
        }
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags | up,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Desktop events as SendInput records.
pub fn inputs(events: &[super::Event]) -> Vec<INPUT> {
    let mut out = Vec::new();
    let (mut dx, mut dy) = (0, 0);
    for e in events {
        match (e.kind, e.code) {
            (code::EV_KEY, c) => {
                let down = e.value != 0;
                if let Some((d, u, data)) = mouse_flags(c) {
                    out.push(mouse_input(0, 0, data, if down { d } else { u }));
                } else if let Some(key) = win_key(c) {
                    out.push(key_input(key, down));
                }
            }
            (code::EV_REL, code::REL_X) => dx += e.value,
            (code::EV_REL, code::REL_Y) => dy += e.value,
            (code::EV_REL, code::REL_WHEEL) => {
                // Positive scrolls up on both.
                let data = (e.value * WHEEL_DELTA) as u32;
                out.push(mouse_input(0, 0, data, MOUSEEVENTF_WHEEL));
            }
            _ => {}
        }
    }
    if dx != 0 || dy != 0 {
        out.push(mouse_input(dx, dy, 0, MOUSEEVENTF_MOVE));
    }
    out
}

/// Keyboard and mouse via SendInput.
pub struct VirtualDesktop {
    state: DesktopState,
    /// Last send was refused.
    blocked: bool,
}

impl VirtualDesktop {
    /// Nothing to create on Windows.
    pub fn create() -> io::Result<Self> {
        Ok(Self {
            state: DesktopState::default(),
            blocked: false,
        })
    }

    /// Send changes since last frame.
    pub fn send(&mut self, out: &Output) -> io::Result<()> {
        let events = self.state.frame(out);
        let records = inputs(&events);
        if records.is_empty() {
            return Ok(());
        }
        // SAFETY: slice of valid INPUTs.
        let sent = unsafe {
            SendInput(
                records.len() as u32,
                records.as_ptr(),
                size_of::<INPUT>() as i32,
            )
        };
        let refused = sent as usize != records.len();
        // Report once, not every frame.
        let first = refused && !self.blocked;
        self.blocked = refused;
        if first {
            // UIPI: elevated window focused.
            let e = io::Error::last_os_error();
            return Err(io::Error::other(format!("{e} (elevated window focused?)")));
        }
        Ok(())
    }
}
