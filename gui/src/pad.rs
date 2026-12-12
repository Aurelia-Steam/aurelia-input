//! Live controller picture, clickable.

use std::collections::HashSet;

use egui::epaint::{Mesh, PathShape, PathStroke};
use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape as Paint, Stroke, StrokeKind,
    Ui, Vec2, vec2,
};
use serde_json::Value;

use crate::theme;

/// Height per unit of width.
const ASPECT: f32 = 0.81;

/// Room above for trigger tags.
const TOP: f32 = 0.045;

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
pub const CONTROLS: &[Control] = &[
    c(
        "left_trigger",
        Some("click"),
        "LT",
        Trigger,
        (0.075, -0.012),
        (0.09, 0.042),
    ),
    c(
        "right_trigger",
        Some("click"),
        "RT",
        Trigger,
        (0.925, -0.012),
        (0.09, 0.042),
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

/// Live input from daemon events.
#[derive(Default)]
pub struct Live {
    /// Held source/input pairs.
    pub held: HashSet<(String, String)>,
    /// Last state event pad.
    pub pad: Option<Value>,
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

    /// Accel and gyro, if reported.
    fn motion(&self) -> Option<([f32; 3], [f32; 3])> {
        let m = self.pad.as_ref()?.get("motion")?;
        let three = |v: &Value| -> Option<[f32; 3]> {
            let a = v.as_array()?;
            Some([
                a.first()?.as_f64()? as f32,
                a.get(1)?.as_f64()? as f32,
                a.get(2)?.as_f64()? as f32,
            ])
        };
        Some((three(&m["accel"])?, three(&m["gyro"])?))
    }
}

struct Canvas {
    frame: Rect,
}

impl Canvas {
    fn at(&self, (x, y): (f32, f32)) -> Pos2 {
        self.frame.min + vec2(x, y + TOP) * self.frame.width()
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
fn body(p: &egui::Painter, cv: &Canvas) {
    let points: Vec<Pos2> = SILHOUETTE.iter().map(|&xy| cv.at(xy)).collect();
    let outline = smooth(&points, 10, true);
    // Star-shaped, so a fan works.
    let mut mesh = Mesh::default();
    mesh.colored_vertex(cv.at((0.5, 0.35)), BODY);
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
    let contour: Vec<Pos2> = CONTOUR.iter().map(|&xy| cv.at(xy)).collect();
    p.add(PathShape::line(
        smooth(&contour, 10, false),
        PathStroke::new(1.0, FAINT),
    ));
}

/// Plus-shaped outline of the D-pad.
fn dpad_cross(p: &egui::Painter, cv: &Canvas, stroke: Stroke) {
    let o = cv.at(DPAD);
    let a = cv.len(ARM) / 2.0;
    let b = cv.len(ARM) * 1.5;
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

/// Tilt from gravity, plus spin bar.
fn gyro_box(ui: &Ui, p: &egui::Painter, cv: &Canvas, live: &Live) {
    let rect = Rect::from_center_size(cv.at((0.5, 0.37)), cv.size((0.036, 0.055)));
    p.rect(rect, 3.0, BODY, Stroke::new(1.0, FAINT), StrokeKind::Middle);
    let motion = live.motion();
    let (roll, pitch) = motion.map_or((0.0, 0.0), |([ax, ay, az], _)| (ax.atan2(ay), az.atan2(ay)));
    let centre = rect.center() + vec2(0.0, pitch.clamp(-1.0, 1.0) * rect.height() * 0.2);
    let half = vec2(rect.width() * 0.26, rect.height() * 0.28);
    let (sin, cos) = (-roll).sin_cos();
    let turn = |v: Vec2| centre + vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos);
    let corners = vec![
        turn(vec2(-half.x, -half.y)),
        turn(vec2(half.x, -half.y)),
        turn(vec2(half.x, half.y)),
        turn(vec2(-half.x, half.y)),
    ];
    let color = if motion.is_some() {
        theme::ACCENT
    } else {
        FAINT
    };
    p.add(PathShape::convex_polygon(
        corners,
        color.gamma_multiply(0.3),
        Stroke::new(1.2, color),
    ));
    if let Some((_, gyro)) = motion {
        let spin = gyro.iter().map(|g| g.abs()).fold(0.0, f32::max);
        let fill = (spin / 6.0).clamp(0.0, 1.0);
        let bar = Rect::from_min_size(
            rect.left_bottom() + vec2(0.0, 3.0),
            vec2((rect.width() * fill).max(1.0), 2.0),
        );
        p.rect_filled(bar, 1.0, theme::ACCENT);
    }
    let resp = ui.interact(rect, ui.scope_id().with("gyro"), Sense::hover());
    resp.on_hover_text(if motion.is_some() {
        "Gyro: the box tilts with the controller"
    } else {
        "Gyro: no motion data yet"
    });
}

/// Steam logo, simplified.
fn steam_button(p: &egui::Painter, cv: &Canvas) {
    let o = cv.at(STEAM);
    let r = cv.len(0.031);
    p.circle(o, r, BODY, Stroke::new(cv.line(), LINE));
    p.circle_stroke(
        o + vec2(r * 0.22, -r * 0.2),
        r * 0.28,
        Stroke::new(1.3, LINE),
    );
    p.circle_filled(o + vec2(-r * 0.3, r * 0.3), r * 0.16, LINE);
    p.line_segment(
        [o + vec2(-r * 0.3, r * 0.3), o + vec2(r * 0.05, r * 0.02)],
        Stroke::new(1.3, LINE),
    );
}

/// Draw; returns the clicked control.
pub fn show(ui: &mut Ui, live: &Live, selected: Option<&str>) -> Option<Control> {
    let width = ui.available_width().min(760.0);
    let (frame, _) = ui.allocate_exact_size(vec2(width, width * ASPECT), Sense::hover());
    let p = ui.painter_at(frame.expand(4.0));
    let cv = Canvas { frame };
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
                if chosen && ctl.input == Some("dpad_north") {
                    dpad_cross(&p, &cv, stroke);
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
                p.circle(cap, r * 0.76, fill, Stroke::new(cv.line(), LINE));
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
    for (i, ctl) in CONTROLS.iter().enumerate() {
        if ctl.shape == Bumper {
            draw(ctl, i);
        }
    }
    body(&p, &cv);
    for (i, ctl) in CONTROLS.iter().enumerate() {
        if ctl.shape != Bumper {
            draw(ctl, i);
        }
    }
    dpad_cross(
        &p,
        &cv,
        if selected == Some("dpad") {
            Stroke::new(cv.line() + 1.0, theme::ACCENT)
        } else {
            edge
        },
    );
    steam_button(&p, &cv);
    // Sensor dot above Steam.
    p.circle_filled(cv.at((0.5, 0.145)), 2.0, FAINT);
    gyro_box(ui, &p, &cv, live);
    p.text(
        cv.at((0.5, 0.745)),
        Align2::CENTER_CENTER,
        "L4/L5 and R4/R5 are the back buttons",
        cv.font(11.0),
        Color32::GRAY,
    );
    clicked
}
