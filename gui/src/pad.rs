//! Live controller picture, clickable.

use std::collections::HashSet;

use egui::epaint::{Mesh, PathShape, PathStroke};
use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape as Paint, Stroke, StrokeKind,
    Ui, Vec2, vec2,
};
use serde_json::Value;

use aurelia_input::kind::PadKind;

use crate::theme;

/// Height per unit of width.
const ASPECT: f32 = 0.684;

/// Shift up; trigger tags touch top.
const TOP: f32 = -0.036;

const BODY: Color32 = Color32::from_rgb(13, 15, 19);
const LINE: Color32 = Color32::from_rgb(236, 238, 242);
const FAINT: Color32 = Color32::from_rgb(70, 74, 84);
const KEY: Color32 = Color32::from_rgb(13, 15, 19);
const KEY_HOVER: Color32 = Color32::from_rgb(44, 48, 58);

/// Front outline, clockwise, width units.
const SILHOUETTE: &[(f32, f32)] = &[
    (0.5, 0.067),
    (0.698, 0.073),
    (0.8, 0.09),
    (0.855, 0.119),
    (0.895, 0.196),
    (0.923, 0.321),
    (0.951, 0.475),
    (0.965, 0.615),
    (0.944, 0.684),
    (0.888, 0.705),
    (0.818, 0.691),
    (0.77, 0.636),
    (0.721, 0.589),
    (0.665, 0.577),
    (0.5, 0.575),
    (0.335, 0.577),
    (0.279, 0.589),
    (0.23, 0.636),
    (0.182, 0.691),
    (0.112, 0.705),
    (0.056, 0.684),
    (0.035, 0.615),
    (0.049, 0.475),
    (0.077, 0.321),
    (0.105, 0.196),
    (0.145, 0.119),
    (0.2, 0.09),
    (0.302, 0.073),
];

/// Faint palm contour, open curve.
const CONTOUR: &[(f32, f32)] = &[
    (0.14, 0.656),
    (0.155, 0.45),
    (0.18, 0.35),
    (0.23, 0.31),
    (0.32, 0.3),
    (0.5, 0.3),
    (0.68, 0.3),
    (0.77, 0.31),
    (0.82, 0.35),
    (0.845, 0.45),
    (0.86, 0.656),
];

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Round,
    Pill,
    Arm,
    Bumper,
    Stick,
    /// Trackpad, tilt in radians.
    Trackpad(f32),
    Trigger,
    Grip,
}

/// One clickable control.
#[derive(Clone, Copy)]
pub struct Control {
    pub source: &'static str,
    pub input: Option<&'static str>,
    label: &'static str,
    shape: Shape,
    /// Centre, width units.
    at: (f32, f32),
    size: (f32, f32),
}

const fn c(
    source: &'static str,
    input: Option<&'static str>,
    label: &'static str,
    shape: Shape,
    at: (f32, f32),
    size: (f32, f32),
) -> Control {
    Control {
        source,
        input,
        label,
        shape,
        at,
        size,
    }
}

use Shape::*;

const DPAD: (f32, f32) = (0.214, 0.209);
const FACE: (f32, f32) = (0.785, 0.213);
const ARM: f32 = 0.045;
const FACE_GAP: f32 = 0.0545;
const FACE_SIZE: (f32, f32) = (0.058, 0.058);
const STEAM: (f32, f32) = (0.5, 0.212);
const TILT: f32 = 0.1;

/// Steam Controller (2026) controls.
const TRITON_CONTROLS: &[Control] = &[
    c(
        "left_trigger",
        Some("click"),
        "LT",
        Trigger,
        (0.082, 0.062),
        (0.075, 0.04),
    ),
    c(
        "right_trigger",
        Some("click"),
        "RT",
        Trigger,
        (0.918, 0.062),
        (0.075, 0.04),
    ),
    c(
        "switch",
        Some("left_bumper"),
        "LB",
        Bumper,
        (0.225, 0.083),
        (0.15, 0.064),
    ),
    c(
        "switch",
        Some("right_bumper"),
        "RB",
        Bumper,
        (0.775, 0.083),
        (0.15, 0.064),
    ),
    c(
        "dpad",
        Some("dpad_north"),
        "",
        Arm,
        (DPAD.0, DPAD.1 - ARM),
        (ARM, ARM),
    ),
    c(
        "dpad",
        Some("dpad_south"),
        "",
        Arm,
        (DPAD.0, DPAD.1 + ARM),
        (ARM, ARM),
    ),
    c(
        "dpad",
        Some("dpad_west"),
        "",
        Arm,
        (DPAD.0 - ARM, DPAD.1),
        (ARM, ARM),
    ),
    c(
        "dpad",
        Some("dpad_east"),
        "",
        Arm,
        (DPAD.0 + ARM, DPAD.1),
        (ARM, ARM),
    ),
    c("joystick", None, "", Stick, (0.363, 0.279), (0.112, 0.112)),
    c(
        "right_joystick",
        None,
        "",
        Stick,
        (0.636, 0.279),
        (0.112, 0.112),
    ),
    c(
        "button_diamond",
        Some("button_y"),
        "Y",
        Round,
        (FACE.0, FACE.1 - FACE_GAP),
        FACE_SIZE,
    ),
    c(
        "button_diamond",
        Some("button_a"),
        "A",
        Round,
        (FACE.0, FACE.1 + FACE_GAP),
        FACE_SIZE,
    ),
    c(
        "button_diamond",
        Some("button_x"),
        "X",
        Round,
        (FACE.0 - FACE_GAP, FACE.1),
        FACE_SIZE,
    ),
    c(
        "button_diamond",
        Some("button_b"),
        "B",
        Round,
        (FACE.0 + FACE_GAP, FACE.1),
        FACE_SIZE,
    ),
    c(
        "switch",
        Some("button_menu"),
        "⧉",
        Pill,
        (0.337, 0.145),
        (0.058, 0.025),
    ),
    c(
        "switch",
        Some("button_escape"),
        "≡",
        Pill,
        (0.663, 0.145),
        (0.058, 0.025),
    ),
    c(
        "switch",
        Some("button_capture"),
        "•••",
        Pill,
        (0.5, 0.454),
        (0.073, 0.027),
    ),
    c(
        "left_trackpad",
        None,
        "",
        Trackpad(TILT),
        (0.324, 0.451),
        (0.195, 0.195),
    ),
    c(
        "right_trackpad",
        None,
        "",
        Trackpad(-TILT),
        (0.677, 0.451),
        (0.195, 0.195),
    ),
    c(
        "switch",
        Some("button_back_left_upper"),
        "L4",
        Grip,
        (0.12, 0.52),
        (0.07, 0.034),
    ),
    c(
        "switch",
        Some("button_back_left"),
        "L5",
        Grip,
        (0.13, 0.61),
        (0.07, 0.034),
    ),
    c(
        "switch",
        Some("button_back_right_upper"),
        "R4",
        Grip,
        (0.88, 0.52),
        (0.07, 0.034),
    ),
    c(
        "switch",
        Some("button_back_right"),
        "R5",
        Grip,
        (0.87, 0.61),
        (0.07, 0.034),
    ),
];

/// Body outline piece.
enum Outline {
    /// Spline points and fan centre.
    Spline(&'static [(f32, f32)], (f32, f32)),
    /// Centre, half size, corner radius.
    Rounded((f32, f32), (f32, f32), f32),
}

/// Logo in the middle.
#[derive(Clone, Copy)]
enum Badge {
    Steam((f32, f32)),
    Xbox((f32, f32)),
    None,
}

/// One controller drawing.
struct Model {
    outlines: &'static [Outline],
    contour: &'static [(f32, f32)],
    controls: &'static [Control],
    /// D-pad cross centre, arm length.
    cross: Option<((f32, f32), f32)>,
    badge: Badge,
    /// Gyro view centre.
    gyro: Option<(f32, f32)>,
    /// Height per width, upward shift.
    aspect: f32,
    top: f32,
}

const TRITON: Model = Model {
    outlines: &[Outline::Spline(SILHOUETTE, (0.5, 0.35))],
    contour: CONTOUR,
    controls: TRITON_CONTROLS,
    cross: Some((DPAD, ARM)),
    badge: Badge::Steam(STEAM),
    gyro: Some((0.5, 0.345)),
    aspect: ASPECT,
    top: TOP,
};

/// Xbox 360 front outline.
const X360_BODY: &[(f32, f32)] = &[
    (0.5, 0.115),
    (0.66, 0.11),
    (0.78, 0.125),
    (0.86, 0.165),
    (0.91, 0.24),
    (0.94, 0.35),
    (0.96, 0.48),
    (0.95, 0.59),
    (0.91, 0.66),
    (0.85, 0.68),
    (0.79, 0.64),
    (0.73, 0.55),
    (0.66, 0.49),
    (0.5, 0.48),
    (0.34, 0.49),
    (0.27, 0.55),
    (0.21, 0.64),
    (0.15, 0.68),
    (0.09, 0.66),
    (0.05, 0.59),
    (0.04, 0.48),
    (0.06, 0.35),
    (0.09, 0.24),
    (0.14, 0.165),
    (0.22, 0.125),
    (0.34, 0.11),
];

const X360_DPAD: (f32, f32) = (0.36, 0.39);
const X360_FACE: (f32, f32) = (0.75, 0.25);
const X360_GAP: f32 = 0.05;
const X360_ARM: f32 = 0.04;
const X360_BUTTON: (f32, f32) = (0.055, 0.055);

const X360_CONTROLS: &[Control] = &[
    c(
        "left_trigger",
        Some("click"),
        "LT",
        Trigger,
        (0.14, 0.06),
        (0.075, 0.04),
    ),
    c(
        "right_trigger",
        Some("click"),
        "RT",
        Trigger,
        (0.86, 0.06),
        (0.075, 0.04),
    ),
    c(
        "switch",
        Some("left_bumper"),
        "LB",
        Bumper,
        (0.25, 0.115),
        (0.17, 0.064),
    ),
    c(
        "switch",
        Some("right_bumper"),
        "RB",
        Bumper,
        (0.75, 0.115),
        (0.17, 0.064),
    ),
    c("joystick", None, "", Stick, (0.25, 0.25), (0.11, 0.11)),
    c(
        "right_joystick",
        None,
        "",
        Stick,
        (0.63, 0.39),
        (0.11, 0.11),
    ),
    c(
        "dpad",
        Some("dpad_north"),
        "",
        Arm,
        (X360_DPAD.0, X360_DPAD.1 - X360_ARM),
        (X360_ARM, X360_ARM),
    ),
    c(
        "dpad",
        Some("dpad_south"),
        "",
        Arm,
        (X360_DPAD.0, X360_DPAD.1 + X360_ARM),
        (X360_ARM, X360_ARM),
    ),
    c(
        "dpad",
        Some("dpad_west"),
        "",
        Arm,
        (X360_DPAD.0 - X360_ARM, X360_DPAD.1),
        (X360_ARM, X360_ARM),
    ),
    c(
        "dpad",
        Some("dpad_east"),
        "",
        Arm,
        (X360_DPAD.0 + X360_ARM, X360_DPAD.1),
        (X360_ARM, X360_ARM),
    ),
    c(
        "button_diamond",
        Some("button_y"),
        "Y",
        Round,
        (X360_FACE.0, X360_FACE.1 - X360_GAP),
        X360_BUTTON,
    ),
    c(
        "button_diamond",
        Some("button_a"),
        "A",
        Round,
        (X360_FACE.0, X360_FACE.1 + X360_GAP),
        X360_BUTTON,
    ),
    c(
        "button_diamond",
        Some("button_x"),
        "X",
        Round,
        (X360_FACE.0 - X360_GAP, X360_FACE.1),
        X360_BUTTON,
    ),
    c(
        "button_diamond",
        Some("button_b"),
        "B",
        Round,
        (X360_FACE.0 + X360_GAP, X360_FACE.1),
        X360_BUTTON,
    ),
    c(
        "switch",
        Some("button_menu"),
        "◀",
        Pill,
        (0.41, 0.25),
        (0.05, 0.026),
    ),
    c(
        "switch",
        Some("button_escape"),
        "▶",
        Pill,
        (0.59, 0.25),
        (0.05, 0.026),
    ),
];

const X360: Model = Model {
    outlines: &[Outline::Spline(X360_BODY, (0.5, 0.33))],
    contour: &[],
    controls: X360_CONTROLS,
    cross: Some((X360_DPAD, X360_ARM)),
    badge: Badge::Xbox((0.5, 0.24)),
    gyro: None,
    aspect: ASPECT,
    top: TOP,
};

/// Sideways Joy-Con body.
const JOYCON_BODY: Outline = Outline::Rounded((0.5, 0.36), (0.33, 0.17), 0.15);
const JOYCON_FACE: (f32, f32) = (0.66, 0.36);
const JOYCON_GAP: f32 = 0.058;

/// Sideways face buttons, Xbox positions.
const fn joycon_face() -> [Control; 4] {
    let size = (0.056, 0.056);
    let (x, y) = JOYCON_FACE;
    [
        c(
            "button_diamond",
            Some("button_y"),
            "Y",
            Round,
            (x, y - JOYCON_GAP),
            size,
        ),
        c(
            "button_diamond",
            Some("button_a"),
            "A",
            Round,
            (x, y + JOYCON_GAP),
            size,
        ),
        c(
            "button_diamond",
            Some("button_x"),
            "X",
            Round,
            (x - JOYCON_GAP, y),
            size,
        ),
        c(
            "button_diamond",
            Some("button_b"),
            "B",
            Round,
            (x + JOYCON_GAP, y),
            size,
        ),
    ]
}

const JOYCON_STICK: Control = c("joystick", None, "", Stick, (0.33, 0.36), (0.12, 0.12));
const JOYCON_SL: Control = c(
    "switch",
    Some("left_bumper"),
    "SL",
    Bumper,
    (0.37, 0.185),
    (0.13, 0.06),
);
const JOYCON_SR: Control = c(
    "switch",
    Some("right_bumper"),
    "SR",
    Bumper,
    (0.63, 0.185),
    (0.13, 0.06),
);

const JOYCON_LEFT_CONTROLS: &[Control] = &{
    let f = joycon_face();
    [
        JOYCON_SL,
        JOYCON_SR,
        JOYCON_STICK,
        f[0],
        f[1],
        f[2],
        f[3],
        c(
            "switch",
            Some("button_escape"),
            "−",
            Pill,
            (0.24, 0.255),
            (0.045, 0.024),
        ),
        c(
            "switch",
            Some("button_back_left_upper"),
            "L",
            Grip,
            (0.13, 0.3),
            (0.06, 0.034),
        ),
        c(
            "switch",
            Some("button_back_left"),
            "ZL",
            Grip,
            (0.13, 0.42),
            (0.06, 0.034),
        ),
    ]
};

const JOYCON_RIGHT_CONTROLS: &[Control] = &{
    let f = joycon_face();
    [
        JOYCON_SL,
        JOYCON_SR,
        JOYCON_STICK,
        f[0],
        f[1],
        f[2],
        f[3],
        c(
            "switch",
            Some("button_escape"),
            "+",
            Pill,
            (0.76, 0.255),
            (0.045, 0.024),
        ),
        c(
            "switch",
            Some("button_back_right_upper"),
            "R",
            Grip,
            (0.87, 0.3),
            (0.06, 0.034),
        ),
        c(
            "switch",
            Some("button_back_right"),
            "ZR",
            Grip,
            (0.87, 0.42),
            (0.06, 0.034),
        ),
    ]
};

const JOYCON_LEFT: Model = Model {
    outlines: &[JOYCON_BODY],
    contour: &[],
    controls: JOYCON_LEFT_CONTROLS,
    cross: None,
    badge: Badge::None,
    gyro: Some((0.5, 0.62)),
    aspect: 0.54,
    top: -0.15,
};

const JOYCON_RIGHT: Model = Model {
    controls: JOYCON_RIGHT_CONTROLS,
    ..JOYCON_LEFT
};

const PAIR_LEFT: (f32, f32) = (0.39, 0.37);
const PAIR_RIGHT: (f32, f32) = (0.61, 0.37);
const PAIR_GAP: f32 = 0.046;
const PAIR_BUTTON: (f32, f32) = (0.046, 0.046);

/// Joy-Cons side by side.
const PAIR_CONTROLS: &[Control] = &[
    c(
        "left_trigger",
        Some("click"),
        "ZL",
        Trigger,
        (0.3, 0.06),
        (0.075, 0.04),
    ),
    c(
        "right_trigger",
        Some("click"),
        "ZR",
        Trigger,
        (0.7, 0.06),
        (0.075, 0.04),
    ),
    c(
        "switch",
        Some("left_bumper"),
        "L",
        Bumper,
        (0.39, 0.125),
        (0.15, 0.06),
    ),
    c(
        "switch",
        Some("right_bumper"),
        "R",
        Bumper,
        (0.61, 0.125),
        (0.15, 0.06),
    ),
    c("joystick", None, "", Stick, (0.39, 0.23), (0.1, 0.1)),
    c("right_joystick", None, "", Stick, (0.61, 0.43), (0.1, 0.1)),
    c(
        "dpad",
        Some("dpad_north"),
        "▲",
        Round,
        (PAIR_LEFT.0, 0.43 - PAIR_GAP),
        PAIR_BUTTON,
    ),
    c(
        "dpad",
        Some("dpad_south"),
        "▼",
        Round,
        (PAIR_LEFT.0, 0.43 + PAIR_GAP),
        PAIR_BUTTON,
    ),
    c(
        "dpad",
        Some("dpad_west"),
        "◀",
        Round,
        (PAIR_LEFT.0 - PAIR_GAP, 0.43),
        PAIR_BUTTON,
    ),
    c(
        "dpad",
        Some("dpad_east"),
        "▶",
        Round,
        (PAIR_LEFT.0 + PAIR_GAP, 0.43),
        PAIR_BUTTON,
    ),
    // Nintendo letters, SDL positions.
    c(
        "button_diamond",
        Some("button_y"),
        "X",
        Round,
        (PAIR_RIGHT.0, 0.23 - PAIR_GAP),
        PAIR_BUTTON,
    ),
    c(
        "button_diamond",
        Some("button_a"),
        "B",
        Round,
        (PAIR_RIGHT.0, 0.23 + PAIR_GAP),
        PAIR_BUTTON,
    ),
    c(
        "button_diamond",
        Some("button_x"),
        "Y",
        Round,
        (PAIR_RIGHT.0 - PAIR_GAP, 0.23),
        PAIR_BUTTON,
    ),
    c(
        "button_diamond",
        Some("button_b"),
        "A",
        Round,
        (PAIR_RIGHT.0 + PAIR_GAP, 0.23),
        PAIR_BUTTON,
    ),
    c(
        "switch",
        Some("button_menu"),
        "−",
        Pill,
        (0.45, 0.17),
        (0.04, 0.022),
    ),
    c(
        "switch",
        Some("button_escape"),
        "+",
        Pill,
        (0.55, 0.17),
        (0.04, 0.022),
    ),
    c(
        "switch",
        Some("button_capture"),
        "◻",
        Pill,
        (0.42, 0.55),
        (0.04, 0.03),
    ),
];

const PAIR: Model = Model {
    outlines: &[
        Outline::Rounded(PAIR_LEFT, (0.1, 0.25), 0.07),
        Outline::Rounded(PAIR_RIGHT, (0.1, 0.25), 0.07),
    ],
    contour: &[],
    controls: PAIR_CONTROLS,
    cross: None,
    badge: Badge::None,
    gyro: Some((0.5, 0.67)),
    aspect: 0.71,
    top: TOP,
};

fn model(kind: PadKind) -> &'static Model {
    match kind {
        PadKind::SteamController => &TRITON,
        PadKind::Xbox360 | PadKind::Other => &X360,
        PadKind::JoyConLeft => &JOYCON_LEFT,
        PadKind::JoyConRight => &JOYCON_RIGHT,
        PadKind::JoyConPair => &PAIR,
    }
}

/// Live input from daemon events.
#[derive(Default)]
pub struct Live {
    /// Held source/input pairs.
    pub held: HashSet<(String, String)>,
    /// Last state event pad.
    pub pad: Option<Value>,
    /// Orientation from motion data.
    pub attitude: crate::gyro::Attitude,
}

impl Live {
    pub fn is_held(&self, source: &str, input: Option<&str>) -> bool {
        self.held
            .iter()
            .any(|(s, i)| s == source && input.is_none_or(|want| want == i))
    }

    fn axis(&self, key: &str) -> Option<(f32, f32)> {
        let v = self.pad.as_ref()?.get(key)?;
        Some((v["x"].as_f64()? as f32, v["y"].as_f64()? as f32))
    }

    fn touch(&self, key: &str) -> Option<(f32, f32)> {
        let v = self.pad.as_ref()?.get(key)?;
        v["touched"]
            .as_bool()
            .filter(|t| *t)
            .and(Some((v["x"].as_f64()? as f32, v["y"].as_f64()? as f32)))
    }

    fn trigger(&self, key: &str) -> f32 {
        self.pad
            .as_ref()
            .and_then(|p| p[key].as_f64())
            .unwrap_or(0.0) as f32
    }
}

struct Canvas {
    frame: Rect,
    top: f32,
}

impl Canvas {
    fn at(&self, (x, y): (f32, f32)) -> Pos2 {
        self.frame.min + vec2(x, y + self.top) * self.frame.width()
    }

    fn len(&self, v: f32) -> f32 {
        v * self.frame.width()
    }

    fn size(&self, (w, h): (f32, f32)) -> Vec2 {
        vec2(self.len(w), self.len(h))
    }

    fn font(&self, px: f32) -> FontId {
        FontId::proportional(px * (self.frame.width() / 600.0).clamp(0.8, 1.4))
    }

    fn line(&self) -> f32 {
        self.len(0.0035).clamp(1.3, 2.2)
    }
}

/// Catmull-Rom point between p1 and p2.
fn spline(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Pos2 {
    let (t2, t3) = (t * t, t * t * t);
    (0.5 * ((2.0 * p1)
        + (p2 - p0) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3))
        .to_pos2()
}

/// Smooth curve through points.
fn smooth(points: &[Pos2], steps: usize, closed: bool) -> Vec<Pos2> {
    let n = points.len();
    let get = |i: isize| {
        let i = if closed {
            i.rem_euclid(n as isize)
        } else {
            i.clamp(0, n as isize - 1)
        };
        points[i as usize].to_vec2()
    };
    let segments = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(segments * steps + 1);
    for i in 0..segments as isize {
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            out.push(spline(get(i - 1), get(i), get(i + 1), get(i + 2), t));
        }
    }
    if !closed {
        out.push(points[n - 1]);
    }
    out
}

/// Rounded rect outline, turned by angle.
fn rounded(centre: Pos2, half: Vec2, radius: f32, angle: f32) -> Vec<Pos2> {
    let corners = [
        (vec2(half.x - radius, half.y - radius), 0.0),
        (vec2(-half.x + radius, half.y - radius), 0.5),
        (vec2(-half.x + radius, -half.y + radius), 1.0),
        (vec2(half.x - radius, -half.y + radius), 1.5),
    ];
    let (sin, cos) = angle.sin_cos();
    let mut out = Vec::new();
    for (corner, start) in corners {
        for s in 0..=6 {
            let a = (start + s as f32 / 12.0) * std::f32::consts::PI;
            let v = corner + vec2(a.cos(), a.sin()) * radius;
            out.push(centre + vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos));
        }
    }
    out
}

/// Body fill, outline and contour.
fn body(p: &egui::Painter, cv: &Canvas, model: &Model) {
    for piece in model.outlines {
        let (outline, centre) = match piece {
            Outline::Spline(points, centre) => {
                let points: Vec<Pos2> = points.iter().map(|&xy| cv.at(xy)).collect();
                (smooth(&points, 10, true), cv.at(*centre))
            }
            Outline::Rounded(at, half, radius) => {
                let centre = cv.at(*at);
                let shape = rounded(centre, cv.size(*half), cv.len(*radius), 0.0);
                (shape, centre)
            }
        };
        // Star-shaped, so a fan works.
        let mut mesh = Mesh::default();
        mesh.colored_vertex(centre, BODY);
        for &pt in &outline {
            mesh.colored_vertex(pt, BODY);
        }
        let n = outline.len() as u32;
        for i in 0..n {
            mesh.add_triangle(0, i + 1, (i + 1) % n + 1);
        }
        p.add(Paint::mesh(mesh));
        p.add(PathShape::closed_line(
            outline,
            PathStroke::new(cv.line() * 1.3, LINE),
        ));
    }
    if !model.contour.is_empty() {
        let contour: Vec<Pos2> = model.contour.iter().map(|&xy| cv.at(xy)).collect();
        p.add(PathShape::line(
            smooth(&contour, 10, false),
            PathStroke::new(1.0, FAINT),
        ));
    }
}

/// Plus-shaped outline of the D-pad.
fn dpad_cross(p: &egui::Painter, cv: &Canvas, (at, arm): ((f32, f32), f32), stroke: Stroke) {
    let o = cv.at(at);
    let a = cv.len(arm) / 2.0;
    let b = cv.len(arm) * 1.5;
    let pts = [
        (-a, -b),
        (a, -b),
        (a, -a),
        (b, -a),
        (b, a),
        (a, a),
        (a, b),
        (-a, b),
        (-a, a),
        (-b, a),
        (-b, -a),
        (-a, -a),
    ];
    let outline: Vec<Pos2> = pts.iter().map(|&(x, y)| o + vec2(x, y)).collect();
    p.add(PathShape::closed_line(outline, stroke));
}

/// 3D attitude view; click recentres.
fn gyro_view(ui: &Ui, p: &egui::Painter, cv: &Canvas, live: &Live, at: (f32, f32)) {
    let rect = Rect::from_center_size(cv.at(at), cv.size((0.12, 0.12)));
    crate::gyro::draw(p, rect, &live.attitude, crate::gyro::logo_texture(ui.ctx()));
    let resp = ui.interact(rect, ui.scope_id().with("gyro"), Sense::click());
    if resp.clicked() {
        live.attitude.recenter();
    }
    resp.on_hover_text(if live.attitude.seen {
        "Gyro orientation; click to recentre"
    } else {
        "Gyro: no motion data yet"
    });
}

/// Draw; returns the clicked control.
pub fn show(ui: &mut Ui, live: &Live, selected: Option<&str>, kind: PadKind) -> Option<Control> {
    let model = model(kind);
    let width = ui.available_width().min(760.0);
    let (frame, _) = ui.allocate_exact_size(vec2(width, width * model.aspect), Sense::hover());
    let p = ui.painter_at(frame.expand(4.0));
    let cv = Canvas {
        frame,
        top: model.top,
    };
    let edge = Stroke::new(cv.line(), LINE);

    let mut clicked = None;
    let mut draw = |ctl: &Control, i: usize| {
        let centre = cv.at(ctl.at);
        let full = Rect::from_center_size(centre, cv.size(ctl.size));
        let mut rect = full;
        if ctl.shape == Bumper {
            // Only the top shows.
            rect.max.y = rect.min.y + rect.height() * 0.45;
        }
        let id = ui.scope_id().with(("pad-control", i));
        let resp = ui.interact(rect, id, Sense::click());
        let held = live.is_held(ctl.source, ctl.input);
        let chosen = selected == Some(ctl.source);
        let fill = if held {
            theme::ACCENT
        } else if resp.hovered() {
            KEY_HOVER
        } else {
            KEY
        };
        let stroke = if chosen {
            Stroke::new(cv.line() + 1.0, theme::ACCENT)
        } else {
            edge
        };
        let mut text_at = centre;
        let text_color = if held { Color32::BLACK } else { LINE };
        match ctl.shape {
            Round => {
                p.circle(centre, rect.width() / 2.0, fill, stroke);
            }
            Pill => {
                p.rect(
                    rect,
                    CornerRadius::same(255),
                    fill,
                    stroke,
                    StrokeKind::Middle,
                );
            }
            Grip => {
                let line = if chosen {
                    stroke
                } else {
                    Stroke::new(1.0, FAINT)
                };
                p.rect(
                    rect,
                    CornerRadius::same(255),
                    fill,
                    line,
                    StrokeKind::Middle,
                );
            }
            Arm => {
                if held || resp.hovered() {
                    p.rect_filled(rect.shrink(1.5), 2.0, fill);
                }
                if chosen
                    && ctl.input == Some("dpad_north")
                    && let Some(cross) = model.cross
                {
                    dpad_cross(&p, &cv, cross, stroke);
                }
            }
            Bumper => {
                p.rect(full, 14.0, fill, stroke, StrokeKind::Middle);
                text_at = rect.center();
            }
            Trigger => {
                p.rect(rect, 6.0, fill, stroke, StrokeKind::Middle);
                let pull = live.trigger(ctl.source);
                if pull > 0.02 {
                    let mut bar = rect.shrink(3.0);
                    bar.min.y = bar.max.y - 2.5;
                    bar.max.x = bar.min.x + bar.width() * pull;
                    p.rect_filled(bar, 1.0, theme::ACCENT);
                }
            }
            Stick => {
                let r = rect.width() / 2.0;
                p.circle(centre, r, BODY, stroke);
                let side = if ctl.source == "joystick" {
                    "left_stick"
                } else {
                    "right_stick"
                };
                let (x, y) = live.axis(side).unwrap_or((0.0, 0.0));
                let cap = centre + vec2(x, -y) * r * 0.2;
                p.circle(cap, r * 0.6, fill, Stroke::new(cv.line(), LINE));
            }
            Trackpad(angle) => {
                let line = if held {
                    Stroke::new(cv.line() + 1.0, theme::ACCENT)
                } else {
                    stroke
                };
                let pad_fill = if resp.hovered() { KEY_HOVER } else { BODY };
                let outline = rounded(centre, rect.size() / 2.0, rect.width() * 0.12, angle);
                p.add(PathShape::convex_polygon(outline, pad_fill, line));
                let pad = if ctl.source == "left_trackpad" {
                    "left_pad"
                } else {
                    "right_pad"
                };
                if let Some((x, y)) = live.touch(pad) {
                    let v = vec2(x, -y) * rect.width() / 2.0;
                    let (sin, cos) = angle.sin_cos();
                    let dot = centre + vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos);
                    p.circle_filled(dot, 6.0, theme::ACCENT);
                }
            }
        }
        if !ctl.label.is_empty() {
            let px = match ctl.shape {
                Round => 15.0,
                Pill => 11.0,
                _ => 12.0,
            };
            let font = if ctl.shape == Round {
                FontId::new(cv.font(px).size, egui::FontFamily::Proportional)
            } else {
                cv.font(px)
            };
            p.text(text_at, Align2::CENTER_CENTER, ctl.label, font, text_color);
        }
        if resp.clicked() {
            clicked = Some(*ctl);
        }
        resp.on_hover_text(ctl.source);
    };

    // Bumpers sit behind the body.
    for (i, ctl) in model.controls.iter().enumerate() {
        if ctl.shape == Bumper {
            draw(ctl, i);
        }
    }
    body(&p, &cv, model);
    for (i, ctl) in model.controls.iter().enumerate() {
        if ctl.shape != Bumper {
            draw(ctl, i);
        }
    }
    if let Some(cross) = model.cross {
        let stroke = if selected == Some("dpad") {
            Stroke::new(cv.line() + 1.0, theme::ACCENT)
        } else {
            edge
        };
        dpad_cross(&p, &cv, cross, stroke);
    }
    match model.badge {
        Badge::Steam(at) => {
            let logo = crate::gyro::logo_texture(ui.ctx());
            p.circle_stroke(cv.at(at), cv.len(0.031), Stroke::new(cv.line(), LINE));
            crate::gyro::steam_badge(&p, cv.at(at), cv.len(0.025), logo, LINE);
            // Sensor dot above Steam.
            p.circle_filled(cv.at((0.5, 0.145)), 2.0, FAINT);
        }
        Badge::Xbox(at) => {
            p.circle_stroke(cv.at(at), cv.len(0.036), Stroke::new(cv.line(), LINE));
            p.text(cv.at(at), Align2::CENTER_CENTER, "X", cv.font(16.0), LINE);
        }
        Badge::None => {}
    }
    if let Some(at) = model.gyro {
        gyro_view(ui, &p, &cv, live, at);
    }
    clicked
}
