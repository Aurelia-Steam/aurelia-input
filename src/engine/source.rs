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

fn directions(pad: &PadState, source: &str) -> Option<Directions> {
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
        // Steam default: pad dpad needs click.
        "left_trackpad" if !pad.pressed(Button::LeftPadClick) => Some([false; 4]),
        "right_trackpad" if !pad.pressed(Button::RightPadClick) => Some([false; 4]),
        _ => stick(pad, source).map(|s| {
            [
                s.y >= STICK_DIRECTION,
                s.x >= STICK_DIRECTION,
                s.y <= -STICK_DIRECTION,
                s.x <= -STICK_DIRECTION,
            ]
        }),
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
    let direction = match input {
        "dpad_north" | "button_y" => Some(0),
        "dpad_east" | "button_b" => Some(1),
        "dpad_south" | "button_a" => Some(2),
        "dpad_west" | "button_x" => Some(3),
        _ => None,
    };
    if let Some(i) = direction {
        return directions(pad, source).is_some_and(|d| d[i]);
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
            let d = directions(pad, source)?;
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
