//! Emulation bindings onto virtual devices.

use super::source;
use crate::binding::Command;
use crate::config::{ActivatorKind, Group};
use crate::pad::{Button, PadState, Stick};

/// Trackpad pixels per unit swipe.
pub const PAD_PIXELS: f32 = 400.0;
/// Stick mouse speed, pixels per second.
pub const STICK_PIXELS_PER_SECOND: f32 = 1200.0;

/// Emulated devices for one frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Output {
    pub pad: PadState,
    /// Held Steam key names.
    pub keys: Vec<String>,
    /// Held Steam mouse button names.
    pub mouse_buttons: Vec<String>,
    /// Wheel ticks, up positive.
    pub wheel: i32,
    /// Mouse motion in pixels.
    pub mouse: (f32, f32),
}

/// Inputs shared by every group.
pub(crate) struct Frame<'a> {
    pub pad: &'a PadState,
    pub prev: &'a PadState,
    pub seconds: f32,
}

/// Wheel bindings held: key, direction.
pub(crate) type Held = Vec<(String, i32)>;

/// Output side for sticks and triggers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    None,
}

/// Source's own side.
fn native_side(source: &str) -> Side {
    match source {
        "joystick" | "left_trackpad" | "left_trigger" => Side::Left,
        "right_joystick" | "right_trackpad" | "right_trigger" => Side::Right,
        _ => Side::None,
    }
}

fn setting<'g>(group: &'g Group, key: &str) -> Option<&'g str> {
    group
        .settings
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.trim())
}

/// Setting: 1 left, 2 right.
fn side(group: &Group, key: &str, source: &str) -> Side {
    match setting(group, key) {
        Some("0") => Side::None,
        Some("1") => Side::Left,
        Some("2") => Side::Right,
        _ => native_side(source),
    }
}

/// Steam sensitivity, percent of default.
fn sensitivity(group: &Group) -> f32 {
    setting(group, "sensitivity")
        .and_then(|v| v.parse::<f32>().ok())
        .map_or(1.0, |v| v / 100.0)
}

/// xinput_button name to output.
fn xinput(out: &mut PadState, name: &str) {
    let button = match name {
        "a" => Button::A,
        "b" => Button::B,
        "x" => Button::X,
        "y" => Button::Y,
        "dpad_up" => Button::DpadUp,
        "dpad_down" => Button::DpadDown,
        "dpad_left" => Button::DpadLeft,
        "dpad_right" => Button::DpadRight,
        "shoulder_left" => Button::LeftBumper,
        "shoulder_right" => Button::RightBumper,
        "start" => Button::Start,
        "select" => Button::Back,
        "guide" => Button::Guide,
        "joystick_left" => Button::LeftStick,
        "joystick_right" => Button::RightStick,
        "trigger_left" => {
            out.left_trigger = 1.0;
            return;
        }
        "trigger_right" => {
            out.right_trigger = 1.0;
            return;
        }
        _ => return,
    };
    out.set(button, true);
}

fn push_unique(list: &mut Vec<String>, name: &str) {
    let name = name.to_ascii_uppercase();
    if !list.contains(&name) {
        list.push(name);
    }
}

/// Keep the stronger stick value.
fn merge(slot: &mut Stick, (x, y): (f32, f32)) {
    if x.hypot(y) > slot.x.hypot(slot.y) {
        *slot = Stick { x, y };
    }
}

fn trackpad<'p>(pad: &'p PadState, source: &str) -> Option<&'p crate::pad::Touch> {
    match source {
        "left_trackpad" => Some(&pad.left_pad),
        "right_trackpad" => Some(&pad.right_pad),
        _ => None,
    }
}

/// Apply one source's group.
pub(crate) fn apply(
    out: &mut Output,
    held: &mut Held,
    frame: &Frame<'_>,
    source_name: &str,
    group: &Group,
) {
    let pad = frame.pad;
    for input in &group.inputs {
        if !source::pressed(pad, source_name, &input.name) {
            continue;
        }
        let full = input
            .activators
            .iter()
            .filter(|a| a.kind == ActivatorKind::FullPress);
        for binding in full.flat_map(|a| &a.bindings) {
            match &binding.command {
                Command::Xinput(name) => xinput(&mut out.pad, name),
                Command::KeyPress(name) => push_unique(&mut out.keys, name),
                Command::MouseButton(name) => push_unique(&mut out.mouse_buttons, name),
                Command::MouseWheel(name) => {
                    let dir = match name.to_ascii_uppercase().as_str() {
                        "SCROLL_UP" => 1,
                        "SCROLL_DOWN" => -1,
                        _ => continue,
                    };
                    held.push((format!("{source_name}/{}/{name}", input.name), dir));
                }
                _ => {}
            }
        }
    }
    if !group.game_actions.is_empty() {
        return;
    }
    match group.mode.as_str() {
        "joystick_move" => {
            let Some(value) = source::analog(pad, source_name, group) else {
                return;
            };
            match side(group, "output_joystick", source_name) {
                Side::Left => merge(&mut out.pad.left_stick, value),
                Side::Right => merge(&mut out.pad.right_stick, value),
                Side::None => {}
            }
        }
        "trigger" => {
            let Some((value, _)) = source::analog(pad, source_name, group) else {
                return;
            };
            match side(group, "output_trigger", source_name) {
                Side::Left => out.pad.left_trigger = out.pad.left_trigger.max(value),
                Side::Right => out.pad.right_trigger = out.pad.right_trigger.max(value),
                Side::None => {}
            }
        }
        "absolute_mouse" => {
            let (Some(now), Some(before)) = (
                trackpad(pad, source_name),
                trackpad(frame.prev, source_name),
            ) else {
                return;
            };
            if now.touched && before.touched {
                let scale = PAD_PIXELS * sensitivity(group);
                // Mouse Y grows downward.
                out.mouse.0 += (now.x - before.x) * scale;
                out.mouse.1 -= (now.y - before.y) * scale;
            }
        }
        "joystick_mouse" => {
            let Some((x, y)) = source::analog(pad, source_name, group) else {
                return;
            };
            let speed = STICK_PIXELS_PER_SECOND * sensitivity(group) * frame.seconds;
            out.mouse.0 += x * speed;
            out.mouse.1 -= y * speed;
        }
        _ => {}
    }
}
