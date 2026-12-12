//! Mouse and camera settings and modes.

use super::{
    Carry, Frame, Output, Side, absolute_mouse, native_side, sensitivity, setting, stick_mouse,
    stick_out, trackpad, travel_tick,
};
use crate::config::Group;
use crate::engine::source;

/// Extra gain per acceleration level.
const ACCEL_GAIN: [f32; 4] = [0.0, 0.5, 1.0, 2.0];
/// Pad units/s for full acceleration.
const ACCEL_SPEED: f32 = 8.0;
/// Stick follows finger this fast.
const FOLLOW_SECONDS: f32 = 0.02;
/// Spring return with joystick_smoothing.
const SPRING_SECONDS: f32 = 0.12;
/// curve_exponent choice to power.
const CURVES: [f32; 5] = [1.0, 0.7, 1.5, 2.0, 3.0];

/// Where stick-like output goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Pad(Side),
    Mouse,
}

fn number(group: &Group, key: &str) -> Option<f32> {
    setting(group, key).and_then(|v| v.parse::<f32>().ok())
}

fn on(group: &Group, key: &str) -> bool {
    number(group, key).is_some_and(|v| v != 0.0)
}

/// Steam output_joystick to target.
pub(super) fn target(group: &Group, source: &str, mouse_default: bool) -> Target {
    match setting(group, "output_joystick") {
        Some("0") => Target::Pad(Side::Left),
        Some("1") => Target::Pad(Side::Right),
        Some("2") => Target::Mouse,
        _ if mouse_default => Target::Mouse,
        _ => Target::Pad(native_side(source)),
    }
}

/// Rotation, inversion and axis scales.
pub(super) fn orient(group: &Group, (x, y): (f32, f32)) -> (f32, f32) {
    let angle = number(group, "rotation").unwrap_or(0.0).to_radians();
    let (sin, cos) = angle.sin_cos();
    // Positive turns clockwise, like Steam.
    let (mut x, mut y) = (x * cos + y * sin, y * cos - x * sin);
    if on(group, "invert_x") {
        x = -x;
    }
    if on(group, "invert_y") {
        y = -y;
    }
    let percent = |key| number(group, key).map_or(1.0, |v| v / 100.0);
    (
        x * percent("sensitivity_horiz_scale"),
        y * percent("sensitivity_vert_scale"),
    )
}

/// Faster swipes go further.
fn accelerate(group: &Group, (x, y): (f32, f32), seconds: f32) -> (f32, f32) {
    let level = number(group, "acceleration").map_or(0, |v| v.clamp(0.0, 3.0) as usize);
    if level == 0 || seconds <= 0.0 {
        return (x, y);
    }
    let speed = x.hypot(y) / seconds;
    let gain = 1.0 + ACCEL_GAIN[level] * (speed / ACCEL_SPEED).min(1.0);
    (x * gain, y * gain)
}

/// Swipe delta after group settings.
pub(super) fn pointer_delta(group: &Group, frame: &Frame<'_>, delta: (f32, f32)) -> (f32, f32) {
    orient(group, accelerate(group, delta, frame.seconds))
}

/// Steam curve_exponent, applied radially.
pub(super) fn curve(group: &Group, (x, y): (f32, f32)) -> (f32, f32) {
    let choice = number(group, "curve_exponent").map_or(0, |v| v.max(0.0) as usize);
    let power = CURVES.get(choice).copied().unwrap_or(1.0);
    let magnitude = x.hypot(y);
    if magnitude == 0.0 || power == 1.0 {
        return (x, y);
    }
    let scaled = magnitude.min(1.0).powf(power);
    (x / magnitude * scaled, y / magnitude * scaled)
}

fn clamp_unit((x, y): (f32, f32)) -> (f32, f32) {
    let magnitude = x.hypot(y);
    if magnitude > 1.0 {
        (x / magnitude, y / magnitude)
    } else {
        (x, y)
    }
}

/// Curve, orientation, then unit clamp.
pub(super) fn shaped(group: &Group, value: (f32, f32)) -> (f32, f32) {
    clamp_unit(orient(group, curve(group, value)))
}

/// Carry slot per source.
fn slot(source: &str) -> Option<usize> {
    Some(match source {
        "joystick" => 0,
        "right_joystick" => 1,
        "left_trackpad" => 2,
        "right_trackpad" => 3,
        _ => return None,
    })
}

/// Movement since last frame.
enum Motion {
    Moved((f32, f32)),
    /// Finger lifted or absent.
    Lifted,
}

fn motion(frame: &Frame<'_>, source: &str) -> Option<Motion> {
    if let (Some((_, now)), Some((_, before))) =
        (trackpad(frame.pad, source), trackpad(frame.prev, source))
    {
        if !(now.touched && before.touched) {
            return Some(Motion::Lifted);
        }
        return Some(Motion::Moved((now.x - before.x, now.y - before.y)));
    }
    let (now, before) = match source {
        "joystick" => (frame.pad.left_stick, frame.prev.left_stick),
        "right_joystick" => (frame.pad.right_stick, frame.prev.right_stick),
        _ => return None,
    };
    Some(Motion::Moved((now.x - before.x, now.y - before.y)))
}

/// Swipe speed becomes stick deflection.
pub(super) fn mouse_joystick(
    out: &mut Output,
    carry: &mut Carry,
    frame: &Frame<'_>,
    source: &str,
    group: &Group,
    camera: bool,
) {
    let (Some(index), Some(motion)) = (slot(source), motion(frame, source)) else {
        return;
    };
    let seconds = frame.seconds;
    let want = match motion {
        Motion::Moved(delta) if seconds > 0.0 => {
            let (x, y) = pointer_delta(group, frame, delta);
            let gain = sensitivity(group) / (frame.tuning.mouse_joystick_speed * seconds);
            clamp_unit((x * gain, y * gain))
        }
        _ => (0.0, 0.0),
    };
    let spring = camera && on(group, "joystick_smoothing");
    let held = &mut carry.stick[index];
    if matches!(motion, Motion::Lifted) && !spring {
        *held = (0.0, 0.0);
    } else if seconds > 0.0 {
        let returning = want.0.hypot(want.1) < held.0.hypot(held.1);
        let tau = if spring && returning {
            SPRING_SECONDS
        } else {
            FOLLOW_SECONDS
        };
        let alpha = 1.0 - (-seconds / tau).exp();
        held.0 += (want.0 - held.0) * alpha;
        held.1 += (want.1 - held.1) * alpha;
    }
    let value = if camera { curve(group, *held) } else { *held };
    if let Target::Pad(side) = target(group, source, false) {
        stick_out(out, side, value);
    }
    if let Some((pad_side, _)) = trackpad(frame.pad, source) {
        match motion {
            Motion::Moved((dx, dy)) => {
                travel_tick(out, carry, frame, pad_side, dx.hypot(dy), group);
            }
            Motion::Lifted => carry.travel[pad_side as usize] = 0.0,
        }
    }
}

/// Camera stick from stick or pad.
pub(super) fn joystick_camera(
    out: &mut Output,
    carry: &mut Carry,
    frame: &Frame<'_>,
    source: &str,
    group: &Group,
) {
    let is_pad = trackpad(frame.pad, source).is_some();
    match target(group, source, false) {
        Target::Mouse if is_pad => absolute_mouse(out, carry, frame, source, group),
        Target::Pad(_) if is_pad => mouse_joystick(out, carry, frame, source, group, true),
        target => {
            let Some(value) = source::analog(frame.pad, source, group) else {
                return;
            };
            match target {
                Target::Pad(side) => stick_out(out, side, shaped(group, value)),
                Target::Mouse => stick_mouse(out, frame, group, value),
            }
        }
    }
}
