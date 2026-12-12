//! Emulation bindings onto virtual devices.

mod pointer;

use super::source;
use crate::binding::Command;
use crate::config::Group;
use crate::pad::{Button, PadState, Stick};

/// Trackpad pixels per unit swipe.
pub const PAD_PIXELS: f32 = 400.0;
/// Pad speed for full stick.
pub const MOUSE_JOYSTICK_SPEED: f32 = 4.0;
/// Stick mouse speed, pixels per second.
pub const STICK_PIXELS_PER_SECOND: f32 = 1200.0;
/// Stick mouse ignores this deflection.
pub const STICK_MOUSE_DEADZONE: f32 = 0.07;
/// Scrollwheel rotation per step, radians.
pub const SCROLL_STEP: f32 = std::f32::consts::PI / 12.0;
/// Ignore angle near pad centre.
const SCROLL_MIN_RADIUS: f32 = 0.3;
/// Trackpad travel per haptic tick.
pub const HAPTIC_TICK_DISTANCE: f32 = 0.09;
/// Left pad default, Steam's spacing.
pub const LEFT_HAPTIC_TICK_DISTANCE: f32 = 0.15;
/// Steam default: medium.
const DEFAULT_HAPTIC_INTENSITY: u8 = 2;
/// Click level, above Steam's 0–3.
pub const CLICK_HAPTIC_INTENSITY: u8 = 4;

/// Tick spacing per trackpad.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct TickDistance {
    #[serde(serialize_with = "crate::settings::short_f32")]
    pub left: f32,
    #[serde(serialize_with = "crate::settings::short_f32")]
    pub right: f32,
}

impl TickDistance {
    pub fn both(distance: f32) -> Self {
        Self {
            left: distance,
            right: distance,
        }
    }

    pub fn side(&self, side: PadSide) -> f32 {
        match side {
            PadSide::Left => self.left,
            PadSide::Right => self.right,
        }
    }
}

/// Old files hold one number.
impl<'de> serde::Deserialize<'de> for TickDistance {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Either {
            One(f32),
            Two {
                left: Option<f32>,
                right: Option<f32>,
            },
        }
        Ok(match Either::deserialize(d)? {
            Either::One(v) => Self::both(v),
            Either::Two { left, right } => Self {
                left: left.unwrap_or(LEFT_HAPTIC_TICK_DISTANCE),
                right: right.unwrap_or(HAPTIC_TICK_DISTANCE),
            },
        })
    }
}

/// Feel knobs, backed by settings.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Tuning {
    /// Stick mouse ignores this deflection.
    #[serde(serialize_with = "crate::settings::short_f32")]
    pub stick_mouse_deadzone: f32,
    /// Trackpad travel per haptic tick.
    pub haptic_tick_distance: TickDistance,
    /// Scrollwheel step, degrees.
    #[serde(serialize_with = "crate::settings::short_f32")]
    pub scroll_step_degrees: f32,
    /// Stick mouse speed, pixels per second.
    #[serde(serialize_with = "crate::settings::short_f32")]
    pub stick_pixels_per_second: f32,
    /// Trackpad pixels per unit swipe.
    #[serde(serialize_with = "crate::settings::short_f32")]
    pub pad_pixels: f32,
    /// Pad units/s for full stick.
    #[serde(serialize_with = "crate::settings::short_f32")]
    pub mouse_joystick_speed: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            stick_mouse_deadzone: STICK_MOUSE_DEADZONE,
            haptic_tick_distance: TickDistance {
                left: LEFT_HAPTIC_TICK_DISTANCE,
                right: HAPTIC_TICK_DISTANCE,
            },
            scroll_step_degrees: SCROLL_STEP.to_degrees(),
            stick_pixels_per_second: STICK_PIXELS_PER_SECOND,
            pad_pixels: PAD_PIXELS,
            mouse_joystick_speed: MOUSE_JOYSTICK_SPEED,
        }
    }
}

impl Tuning {
    /// Out-of-range knobs, by name.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut want = |name: &str, v: f32, lo: f32, hi: f32| {
            if !(lo..=hi).contains(&v) {
                out.push(format!("{name} must be {lo}..{hi}"));
            }
        };
        want("stick_mouse_deadzone", self.stick_mouse_deadzone, 0.0, 0.9);
        let tick = self.haptic_tick_distance;
        want("haptic_tick_distance.left", tick.left, 0.01, 2.0);
        want("haptic_tick_distance.right", tick.right, 0.01, 2.0);
        want("scroll_step_degrees", self.scroll_step_degrees, 1.0, 180.0);
        want(
            "stick_pixels_per_second",
            self.stick_pixels_per_second,
            1.0,
            20000.0,
        );
        want("pad_pixels", self.pad_pixels, 1.0, 10000.0);
        want(
            "mouse_joystick_speed",
            self.mouse_joystick_speed,
            0.1,
            100.0,
        );
        out
    }
}

/// Which trackpad actuator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadSide {
    Left,
    Right,
}

/// One haptic tick request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Haptic {
    pub side: PadSide,
    /// 1 low, 3 high, 4 click.
    pub intensity: u8,
}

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
    /// Haptic ticks to play now.
    pub haptics: Vec<Haptic>,
}

/// Inputs shared by every group.
pub(crate) struct Frame<'a> {
    pub pad: &'a PadState,
    pub prev: &'a PadState,
    pub seconds: f32,
    pub tuning: &'a Tuning,
}

/// State carried between frames.
#[derive(Debug, Clone, Default)]
pub(crate) struct Carry {
    /// Trackpad travel since last tick.
    pub travel: [f32; 2],
    /// Scrollwheel rotation since last step.
    pub scroll: [f32; 2],
    /// Emulated stick per source.
    pub stick: [(f32, f32); 4],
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

/// Steam output_trigger: 1 left, 2 right.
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

fn trackpad<'p>(pad: &'p PadState, source: &str) -> Option<(PadSide, &'p crate::pad::Touch)> {
    match source {
        "left_trackpad" => Some((PadSide::Left, &pad.left_pad)),
        "right_trackpad" => Some((PadSide::Right, &pad.right_pad)),
        _ => None,
    }
}

/// Steam haptic_intensity, 0 is off.
fn haptic_intensity(group: &Group) -> u8 {
    setting(group, "haptic_intensity")
        .and_then(|v| v.parse::<u8>().ok())
        .unwrap_or(DEFAULT_HAPTIC_INTENSITY)
        .min(3)
}

/// Pulse on click down and up.
fn click_haptic(
    out: &mut Output,
    carry: &mut Carry,
    frame: &Frame<'_>,
    source: &str,
    group: &Group,
) {
    let (side, button) = match source {
        "left_trackpad" => (PadSide::Left, Button::LeftPadClick),
        "right_trackpad" => (PadSide::Right, Button::RightPadClick),
        _ => return,
    };
    let edge = frame.pad.pressed(button) != frame.prev.pressed(button);
    if edge && haptic_intensity(group) > 0 {
        // Finger shift shouldn't tick next.
        carry.travel[side as usize] = 0.0;
        out.haptics.push(Haptic {
            side,
            intensity: CLICK_HAPTIC_INTENSITY,
        });
    }
}

/// Haptic tick per travelled distance.
fn travel_tick(
    out: &mut Output,
    carry: &mut Carry,
    frame: &Frame<'_>,
    side: PadSide,
    distance: f32,
    group: &Group,
) {
    let slot = &mut carry.travel[side as usize];
    *slot += distance;
    let intensity = haptic_intensity(group);
    let tick = frame.tuning.haptic_tick_distance.side(side);
    if *slot >= tick {
        *slot %= tick;
        if intensity > 0 {
            out.haptics.push(Haptic { side, intensity });
        }
    }
}

/// Wrap an angle into -pi..pi.
fn wrap(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

/// Circular scrolling on a trackpad.
fn scrollwheel(
    out: &mut Output,
    carry: &mut Carry,
    frame: &Frame<'_>,
    source: &str,
    group: &Group,
) {
    let (Some((side, now)), Some((_, before))) =
        (trackpad(frame.pad, source), trackpad(frame.prev, source))
    else {
        return;
    };
    let slot = &mut carry.scroll[side as usize];
    let radius = |t: &crate::pad::Touch| t.x.hypot(t.y);
    if !(now.touched && before.touched) || radius(now) < SCROLL_MIN_RADIUS {
        *slot = 0.0;
        return;
    }
    if radius(before) < SCROLL_MIN_RADIUS {
        return;
    }
    *slot += wrap(now.y.atan2(now.x) - before.y.atan2(before.x));
    let intensity = haptic_intensity(group);
    let step = setting(group, "scroll_step_degrees")
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|d| *d >= 1.0)
        .unwrap_or(frame.tuning.scroll_step_degrees)
        .to_radians();
    let invert = matches!(setting(group, "scroll_invert"), Some("1" | "true"));
    while slot.abs() >= step {
        // Y up: clockwise lowers angle.
        let input = if (*slot < 0.0) != invert {
            "scroll_clockwise"
        } else {
            "scroll_counterclockwise"
        };
        *slot -= step.copysign(*slot);
        out.wheel += wheel_steps(group, input);
        if intensity > 0 {
            out.haptics.push(Haptic { side, intensity });
        }
    }
}

/// Wheel direction bound to an input.
fn wheel_steps(group: &Group, input: &str) -> i32 {
    let Some(input) = group.inputs.iter().find(|i| i.name == input) else {
        return 0;
    };
    input
        .activators
        .iter()
        .filter(|a| a.kind.is_press())
        .flat_map(|a| &a.bindings)
        .map(|b| match &b.command {
            Command::MouseWheel(name) => match name.to_ascii_uppercase().as_str() {
                "SCROLL_UP" => 1,
                "SCROLL_DOWN" => -1,
                _ => 0,
            },
            _ => 0,
        })
        .sum()
}

/// Drop tiny deflection, rescale rest.
fn stick_deadzone((x, y): (f32, f32), deadzone: f32) -> (f32, f32) {
    let magnitude = x.hypot(y);
    if magnitude <= deadzone {
        return (0.0, 0.0);
    }
    let scaled = (magnitude - deadzone) / (1.0 - deadzone);
    (x / magnitude * scaled, y / magnitude * scaled)
}

/// Trackpad deltas move the mouse.
fn absolute_mouse(
    out: &mut Output,
    carry: &mut Carry,
    frame: &Frame<'_>,
    source: &str,
    group: &Group,
) {
    let (Some((side, now)), Some((_, before))) =
        (trackpad(frame.pad, source), trackpad(frame.prev, source))
    else {
        return;
    };
    if !(now.touched && before.touched) {
        carry.travel[side as usize] = 0.0;
        return;
    }
    let (dx, dy) = (now.x - before.x, now.y - before.y);
    let (mx, my) = pointer::pointer_delta(group, frame, (dx, dy));
    let scale = frame.tuning.pad_pixels * sensitivity(group);
    // Mouse Y grows downward.
    out.mouse.0 += mx * scale;
    out.mouse.1 -= my * scale;
    travel_tick(out, carry, frame, side, dx.hypot(dy), group);
}

/// Stick value onto an output stick.
fn stick_out(out: &mut Output, side: Side, value: (f32, f32)) {
    match side {
        Side::Left => merge(&mut out.pad.left_stick, value),
        Side::Right => merge(&mut out.pad.right_stick, value),
        Side::None => {}
    }
}

/// Stick deflection as mouse speed.
fn stick_mouse(out: &mut Output, frame: &Frame<'_>, group: &Group, value: (f32, f32)) {
    let value = stick_deadzone(value, frame.tuning.stick_mouse_deadzone);
    let (x, y) = pointer::shaped(group, value);
    let speed = frame.tuning.stick_pixels_per_second * sensitivity(group) * frame.seconds;
    out.mouse.0 += x * speed;
    out.mouse.1 -= y * speed;
}

/// Apply one source's group.
pub(crate) fn apply(
    out: &mut Output,
    held: &mut Held,
    carry: &mut Carry,
    frame: &Frame<'_>,
    source_name: &str,
    group: &Group,
) {
    let pad = frame.pad;
    click_haptic(out, carry, frame, source_name, group);
    for input in &group.inputs {
        if !source::pressed_in(pad, source_name, &input.name, group) {
            continue;
        }
        let full = input.activators.iter().filter(|a| a.kind.is_press());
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
            match pointer::target(group, source_name, false) {
                pointer::Target::Pad(side) => stick_out(out, side, value),
                pointer::Target::Mouse => stick_mouse(out, frame, group, value),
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
        "absolute_mouse" => absolute_mouse(out, carry, frame, source_name, group),
        "scrollwheel" => scrollwheel(out, carry, frame, source_name, group),
        "joystick_mouse" => {
            let Some(value) = source::analog(pad, source_name, group) else {
                return;
            };
            match pointer::target(group, source_name, true) {
                pointer::Target::Pad(side) => stick_out(out, side, pointer::shaped(group, value)),
                pointer::Target::Mouse => stick_mouse(out, frame, group, value),
            }
        }
        "mouse_joystick" => pointer::mouse_joystick(out, carry, frame, source_name, group, false),
        "joystick_camera" => pointer::joystick_camera(out, carry, frame, source_name, group),
        _ => {}
    }
}
