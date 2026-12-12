//! Config sources onto the physical pad.

use crate::config::Group;
use crate::pad::{Button, PadState, Stick};

/// Stick deflection that counts as direction.
pub(crate) const STICK_DIRECTION: f32 = 0.5;
/// Trigger pull that counts as click.
pub(crate) const TRIGGER_CLICK: f32 = 0.95;
/// Steam's radius scale for deadzones.
const RADIUS_SCALE: f32 = 32767.0;

/// North, east, south, west.
type Directions = [bool; 4];

fn stick(pad: &PadState, source: &str) -> Option<Stick> {
    match source {
        "joystick" => Some(pad.left_stick),
        "right_joystick" => Some(pad.right_stick),
        "left_trackpad" => Some(pad.left_pad.position()),
        "right_trackpad" => Some(pad.right_pad.position()),
        _ => None,
    }
}

/// Directions, shaped by group settings.
fn directions(pad: &PadState, source: &str, group: Option<&Group>) -> Option<Directions> {
    let buttons = |n, e, s, w| {
        Some([
            pad.pressed(n),
            pad.pressed(e),
            pad.pressed(s),
            pad.pressed(w),
        ])
    };
    match source {
        "button_diamond" => buttons(Button::Y, Button::B, Button::A, Button::X),
        "dpad" => buttons(
            Button::DpadUp,
            Button::DpadRight,
            Button::DpadDown,
            Button::DpadLeft,
        ),
        "left_trackpad" | "right_trackpad" => {
            let (touch, click) = if source == "left_trackpad" {
                (pad.left_pad, Button::LeftPadClick)
            } else {
                (pad.right_pad, Button::RightPadClick)
            };
            // Steam default: pad dpad needs click.
            let needs_click = group.and_then(|g| flag(g, "requires_click")) != Some(false);
            let down = if needs_click {
                pad.pressed(click)
            } else {
                touch.touched
            };
            if !down {
                return Some([false; 4]);
            }
            stick(pad, source).map(|s| stick_directions(s, group))
        }
        _ => stick(pad, source).map(|s| stick_directions(s, group)),
    }
}

/// Threshold and overlap from settings.
fn stick_directions(s: Stick, group: Option<&Group>) -> Directions {
    let threshold = group
        .and_then(|g| setting(g, "deadzone"))
        .map_or(STICK_DIRECTION, |d| d / RADIUS_SCALE);
    let overlap = group.and_then(|g| flag(g, "overlap")) != Some(false);
    let (mut x, mut y) = (s.x, s.y);
    if !overlap {
        // Keep only the dominant axis.
        if x.abs() >= y.abs() {
            y = 0.0;
        } else {
            x = 0.0;
        }
    }
    [
        y >= threshold,
        x >= threshold,
        y <= -threshold,
        x <= -threshold,
    ]
}

/// Steam bools: 0/1 or false/true.
fn flag(group: &Group, key: &str) -> Option<bool> {
    let (_, v) = group.settings.iter().find(|(k, _)| k == key)?;
    match v.trim() {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}

fn switch_button(input: &str) -> Option<Button> {
    Some(match input {
        "button_escape" => Button::Start,
        "button_menu" => Button::Back,
        "left_bumper" => Button::LeftBumper,
        "right_bumper" => Button::RightBumper,
        "button_back_left_upper" => Button::LeftPaddle1,
        "button_back_right_upper" => Button::RightPaddle1,
        "button_back_left" => Button::LeftPaddle2,
        "button_back_right" => Button::RightPaddle2,
        "button_capture" => Button::Capture,
        _ => return None,
    })
}

/// Is this group input held?
pub(crate) fn pressed(pad: &PadState, source: &str, input: &str) -> bool {
    pressed_with(pad, source, input, None)
}

/// Held, honouring the group's settings.
pub(crate) fn pressed_in(pad: &PadState, source: &str, input: &str, group: &Group) -> bool {
    pressed_with(pad, source, input, Some(group))
}

fn pressed_with(pad: &PadState, source: &str, input: &str, group: Option<&Group>) -> bool {
    let direction = match input {
        "dpad_north" | "button_y" => Some(0),
        "dpad_east" | "button_b" => Some(1),
        "dpad_south" | "button_a" => Some(2),
        "dpad_west" | "button_x" => Some(3),
        _ => None,
    };
    if let Some(i) = direction {
        return directions(pad, source, group).is_some_and(|d| d[i]);
    }
    match (source, input) {
        ("joystick", "click") => pad.pressed(Button::LeftStick),
        ("right_joystick", "click") => pad.pressed(Button::RightStick),
        ("left_trackpad", "click") => pad.pressed(Button::LeftPadClick),
        ("right_trackpad", "click") => pad.pressed(Button::RightPadClick),
        // Steam's edge: full pull.
        ("left_trigger", "click" | "edge") => pad.left_trigger >= TRIGGER_CLICK,
        ("right_trigger", "click" | "edge") => pad.right_trigger >= TRIGGER_CLICK,
        ("switch", name) => switch_button(name).is_some_and(|b| pad.pressed(b)),
        _ => false,
    }
}

/// Analog value a source feeds.
pub(crate) fn analog(pad: &PadState, source: &str, group: &Group) -> Option<(f32, f32)> {
    if let Some(s) = stick(pad, source) {
        return Some(shape(s, group));
    }
    match source {
        "left_trigger" => Some((pad.left_trigger, 0.0)),
        "right_trigger" => Some((pad.right_trigger, 0.0)),
        "dpad" => {
            let d = directions(pad, source, Some(group))?;
            let axis =
                |plus: bool, minus: bool| f32::from(u8::from(plus)) - f32::from(u8::from(minus));
            Some((axis(d[1], d[3]), axis(d[0], d[2])))
        }
        _ => None,
    }
}

fn setting(group: &Group, key: &str) -> Option<f32> {
    group
        .settings
        .iter()
        .find(|(k, _)| k == key)
        .and_then(|(_, v)| v.trim().parse().ok())
}

/// Radial deadzone from group settings.
fn shape(stick: Stick, group: &Group) -> (f32, f32) {
    let inner = setting(group, "deadzone_inner_radius").map_or(0.0, |r| r / RADIUS_SCALE);
    let outer = setting(group, "deadzone_outer_radius").map_or(1.0, |r| r / RADIUS_SCALE);
    let magnitude = stick.x.hypot(stick.y);
    if magnitude <= inner || magnitude == 0.0 {
        return (0.0, 0.0);
    }
    let span = (outer - inner).max(f32::EPSILON);
    let scaled = ((magnitude - inner) / span).min(1.0);
    (stick.x / magnitude * scaled, stick.y / magnitude * scaled)
}
