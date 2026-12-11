//! SDL3 gamepad backend.

use std::ffi::{CStr, c_char};

use sdl3_sys::error::SDL_GetError;
use sdl3_sys::gamepad::{
    SDL_CloseGamepad, SDL_Gamepad, SDL_GamepadAxis, SDL_GamepadButton, SDL_GetGamepadAxis,
    SDL_GetGamepadButton, SDL_GetGamepadName, SDL_GetGamepadProduct, SDL_GetGamepadVendor,
    SDL_GetGamepads, SDL_OpenGamepad, SDL_SetGamepadEventsEnabled, SDL_UpdateGamepads,
};
use sdl3_sys::hints::{SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, SDL_SetHint};
use sdl3_sys::init::{SDL_INIT_GAMEPAD, SDL_Init, SDL_Quit};
use sdl3_sys::joystick::{SDL_JoystickID, SDL_SetJoystickEventsEnabled};
use sdl3_sys::stdinc::SDL_free;

use super::pad_from_raw;
use crate::pad::PadState;

/// One connected controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControllerInfo {
    /// SDL instance id, stable while connected.
    pub id: u32,
    pub name: String,
    pub vendor: u16,
    pub product: u16,
}

/// Hotplug result of one update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Added(ControllerInfo),
    Removed(u32),
}

struct Open {
    info: ControllerInfo,
    handle: *mut SDL_Gamepad,
}

/// All controllers SDL can see.
pub struct Controllers {
    open: Vec<Open>,
}

fn sdl_error() -> String {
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

impl Controllers {
    /// Start SDL's gamepad subsystem.
    pub fn init() -> Result<Self, String> {
        // SAFETY: plain SDL calls, main thread.
        unsafe {
            // No window, still want input.
            SDL_SetHint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1".as_ptr());
            if !SDL_Init(SDL_INIT_GAMEPAD) {
                return Err(sdl_error());
            }
            // We poll; no event queue.
            SDL_SetJoystickEventsEnabled(false);
            SDL_SetGamepadEventsEnabled(false);
        }
        Ok(Self { open: Vec::new() })
    }

    /// Refresh devices and their state.
    pub fn update(&mut self) -> Vec<Change> {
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
                ControllerInfo {
                    id,
                    name: text(SDL_GetGamepadName(handle)),
                    vendor: SDL_GetGamepadVendor(handle),
                    product: SDL_GetGamepadProduct(handle),
                }
            };
            changes.push(Change::Added(info.clone()));
            self.open.push(Open { info, handle });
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
        Some(pad_from_raw(pressed, read))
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
            SDL_Quit();
        }
    }
}
