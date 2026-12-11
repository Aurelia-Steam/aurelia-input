//! Emulation bindings onto a virtual pad.

use super::source;
use crate::binding::Command;
use crate::config::{ActivatorKind, Group};
use crate::pad::{Button, PadState, Stick};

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

/// Setting: 1 left, 2 right.
fn side(group: &Group, key: &str, source: &str) -> Side {
    let value = group.settings.iter().find(|(k, _)| k == key);
    match value.map(|(_, v)| v.trim()) {
        Some("0") => Side::None,
        Some("1") => Side::Left,
        Some("2") => Side::Right,
        _ => native_side(source),
    }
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

/// Keep the stronger stick value.
fn merge(slot: &mut Stick, (x, y): (f32, f32)) {
    if x.hypot(y) > slot.x.hypot(slot.y) {
        *slot = Stick { x, y };
    }
}

/// Apply one source's group.
pub(crate) fn apply(out: &mut PadState, pad: &PadState, source_name: &str, group: &Group) {
    for input in &group.inputs {
        if !source::pressed(pad, source_name, &input.name) {
            continue;
        }
        let full = input
            .activators
            .iter()
            .filter(|a| a.kind == ActivatorKind::FullPress);
        for binding in full.flat_map(|a| &a.bindings) {
            if let Command::Xinput(name) = &binding.command {
                xinput(out, name);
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
                Side::Left => merge(&mut out.left_stick, value),
                Side::Right => merge(&mut out.right_stick, value),
                Side::None => {}
            }
        }
        "trigger" => {
            let Some((value, _)) = source::analog(pad, source_name, group) else {
                return;
            };
            match side(group, "output_trigger", source_name) {
                Side::Left => out.left_trigger = out.left_trigger.max(value),
                Side::Right => out.right_trigger = out.right_trigger.max(value),
                Side::None => {}
            }
        }
        _ => {}
    }
}
