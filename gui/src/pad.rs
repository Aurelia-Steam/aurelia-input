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
const ASPECT: f32 = 0.71;

const BODY: Color32 = Color32::from_rgb(226, 228, 232);
const SHADE: Color32 = Color32::from_rgb(198, 201, 207);
const LINE: Color32 = Color32::from_rgb(18, 19, 22);
const KEY: Color32 = Color32::from_rgb(92, 95, 102);
const KEY_HOVER: Color32 = Color32::from_rgb(124, 128, 138);
const WELL: Color32 = Color32::from_rgb(58, 60, 66);

/// Body outline, clockwise, width units.
const SILHOUETTE: &[(f32, f32)] = &[
    (0.50, 0.125),
    (0.68, 0.115),
    (0.84, 0.125),
    (0.93, 0.18),
    (0.97, 0.28),
    (0.975, 0.40),
    (0.96, 0.52),
    (0.92, 0.62),
    (0.85, 0.665),
    (0.77, 0.655),
    (0.71, 0.60),
    (0.64, 0.545),
    (0.50, 0.53),
    (0.36, 0.545),
    (0.29, 0.60),
    (0.23, 0.655),
    (0.15, 0.665),
    (0.08, 0.62),
    (0.04, 0.52),
    (0.025, 0.40),
    (0.03, 0.28),
    (0.07, 0.18),
    (0.16, 0.125),
    (0.32, 0.115),
];

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Round,
    Pill,
    Arm,
    Bumper,
    Stick,
    Trackpad,
    Trigger,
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

const DPAD: (f32, f32) = (0.15, 0.27);
const FACE: (f32, f32) = (0.85, 0.27);
const ARM: f32 = 0.042;
const FACE_GAP: f32 = 0.05;

/// Steam Controller (2026) controls.
pub const CONTROLS: &[Control] = &[
    c(
        "left_trigger",
        Some("click"),
        "LT",
        Trigger,
        (0.10, 0.045),
        (0.10, 0.05),
    ),
    c(
        "right_trigger",
        Some("click"),
        "RT",
        Trigger,
        (0.90, 0.045),
        (0.10, 0.05),
    ),
    c(
        "switch",
        Some("left_bumper"),
        "LB",
        Bumper,
        (0.20, 0.125),
        (0.24, 0.08),
    ),
    c(
        "switch",
        Some("right_bumper"),
        "RB",
        Bumper,
        (0.80, 0.125),
        (0.24, 0.08),
    ),
    c(
        "dpad",
        Some("dpad_north"),
        "▲",
        Arm,
        (DPAD.0, DPAD.1 - ARM),
        (ARM, ARM),
    ),
    c(
        "dpad",
        Some("dpad_south"),
        "▼",
        Arm,
        (DPAD.0, DPAD.1 + ARM),
        (ARM, ARM),
    ),
    c(
        "dpad",
        Some("dpad_west"),
        "◀",
        Arm,
        (DPAD.0 - ARM, DPAD.1),
        (ARM, ARM),
    ),
    c(
        "dpad",
        Some("dpad_east"),
        "▶",
        Arm,
        (DPAD.0 + ARM, DPAD.1),
        (ARM, ARM),
    ),
    c("joystick", None, "", Stick, (0.31, 0.27), (0.13, 0.13)),
    c(
        "right_joystick",
        None,
        "",
        Stick,
        (0.69, 0.27),
        (0.13, 0.13),
    ),
    c(
        "button_diamond",
        Some("button_y"),
        "Y",
        Round,
        (FACE.0, FACE.1 - FACE_GAP),
        (0.052, 0.052),
    ),
    c(
        "button_diamond",
        Some("button_a"),
        "A",
        Round,
        (FACE.0, FACE.1 + FACE_GAP),
        (0.052, 0.052),
    ),
    c(
        "button_diamond",
        Some("button_x"),
        "X",
        Round,
        (FACE.0 - FACE_GAP, FACE.1),
        (0.052, 0.052),
    ),
    c(
        "button_diamond",
        Some("button_b"),
        "B",
        Round,
        (FACE.0 + FACE_GAP, FACE.1),
        (0.052, 0.052),
    ),
    c(
        "switch",
        Some("button_menu"),
        "⧉",
        Round,
        (0.425, 0.19),
        (0.036, 0.036),
    ),
    c(
        "switch",
        Some("button_escape"),
        "≡",
        Round,
        (0.575, 0.19),
        (0.036, 0.036),
    ),
    c(
        "switch",
        Some("button_capture"),
        "…",
        Pill,
        (0.50, 0.375),
        (0.05, 0.026),
    ),
    c(
        "left_trackpad",
        None,
        "",
        Trackpad,
        (0.31, 0.44),
        (0.15, 0.15),
    ),
    c(
        "right_trackpad",
        None,
        "",
        Trackpad,
        (0.69, 0.44),
        (0.15, 0.15),
    ),
    c(
        "switch",
        Some("button_back_left_upper"),
        "L4",
        Pill,
        (0.10, 0.50),
        (0.07, 0.032),
    ),
    c(
        "switch",
        Some("button_back_left"),
        "L5",
        Pill,
        (0.14, 0.585),
        (0.07, 0.032),
    ),
    c(
        "switch",
        Some("button_back_right_upper"),
        "R4",
        Pill,
        (0.90, 0.50),
        (0.07, 0.032),
    ),
    c(
        "switch",
        Some("button_back_right"),
        "R5",
        Pill,
        (0.86, 0.585),
        (0.07, 0.032),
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
        self.frame.min + vec2(x * self.frame.width(), y * self.frame.width())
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
}

/// Closed Catmull-Rom curve through points.
fn smooth(points: &[Pos2], steps: usize) -> Vec<Pos2> {
    let n = points.len();
    let mut out = Vec::with_capacity(n * steps);
    for i in 0..n {
        let p0 = points[(i + n - 1) % n].to_vec2();
        let p1 = points[i].to_vec2();
        let p2 = points[(i + 1) % n].to_vec2();
        let p3 = points[(i + 2) % n].to_vec2();
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            let (t2, t3) = (t * t, t * t * t);
            let v = 0.5
                * ((2.0 * p1)
                    + (p2 - p0) * t
                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                    + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3);
            out.push(v.to_pos2());
        }
    }
    out
}

/// Body fill and outline.
fn body(p: &egui::Painter, cv: &Canvas) {
    let points: Vec<Pos2> = SILHOUETTE.iter().map(|&xy| cv.at(xy)).collect();
    let outline = smooth(&points, 10);
    // Star-shaped, so a fan works.
    let mut mesh = Mesh::default();
    mesh.colored_vertex(cv.at((0.5, 0.34)), BODY);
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
        PathStroke::new(cv.len(0.004).max(1.5), LINE),
    ));
}

fn dpad_cross(p: &egui::Painter, cv: &Canvas, stroke: Stroke) {
    let centre = cv.at(DPAD);
    let long = Rect::from_center_size(centre, cv.size((ARM * 3.0, ARM)));
    let tall = Rect::from_center_size(centre, cv.size((ARM, ARM * 3.0)));
    for rect in [long, tall] {
        p.rect(rect, 4.0, KEY, stroke, StrokeKind::Middle);
    }
    // Hide the overlap seam.
    p.rect_filled(long.shrink2(vec2(1.0, 0.75)), 3.0, KEY);
}

/// Tilt from gravity, plus spin bar.
fn gyro_box(ui: &Ui, p: &egui::Painter, cv: &Canvas, live: &Live) {
    let rect = Rect::from_center_size(cv.at((0.5, 0.275)), cv.size((0.05, 0.085)));
    p.rect(rect, 3.0, WELL, Stroke::new(1.5, LINE), StrokeKind::Middle);
    let motion = live.motion();
    let (roll, pitch) = motion.map_or((0.0, 0.0), |([ax, ay, az], _)| (ax.atan2(ay), az.atan2(ay)));
    let centre = rect.center() + vec2(0.0, pitch.clamp(-1.0, 1.0) * rect.height() * 0.2);
    let half = vec2(rect.width() * 0.28, rect.height() * 0.3);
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
        Color32::from_gray(120)
    };
    p.add(PathShape::convex_polygon(
        corners,
        color.gamma_multiply(0.35),
        Stroke::new(1.5, color),
    ));
    if let Some((_, gyro)) = motion {
        let spin = gyro.iter().map(|g| g.abs()).fold(0.0, f32::max);
        let fill = (spin / 6.0).clamp(0.0, 1.0);
        let bar = Rect::from_min_size(
            rect.left_bottom() + vec2(0.0, 4.0),
            vec2((rect.width() * fill).max(1.0), 3.0),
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

/// Draw; returns the clicked control.
pub fn show(ui: &mut Ui, live: &Live, selected: Option<&str>) -> Option<Control> {
    let width = ui.available_width().min(760.0);
    let (frame, _) = ui.allocate_exact_size(vec2(width, width * ASPECT), Sense::hover());
    let p = ui.painter_at(frame.expand(4.0));
    let cv = Canvas { frame };
    let edge = Stroke::new(1.5, LINE);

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
        let key = if held {
            theme::ACCENT
        } else if resp.hovered() {
            KEY_HOVER
        } else {
            KEY
        };
        let stroke = if chosen {
            Stroke::new(2.5, theme::ACCENT)
        } else {
            edge
        };
        let mut text_at = centre;
        let mut text_color = if held { Color32::BLACK } else { Color32::WHITE };
        match ctl.shape {
            Round => {
                p.circle(centre, rect.width() / 2.0, key, stroke);
            }
            Pill => {
                p.rect(
                    rect,
                    CornerRadius::same(255),
                    key,
                    stroke,
                    StrokeKind::Middle,
                );
            }
            Arm => {
                if held || resp.hovered() {
                    p.rect_filled(rect.shrink(1.0), 3.0, key);
                }
                if chosen && ctl.input == Some("dpad_north") {
                    let cross =
                        Rect::from_center_size(cv.at(DPAD), cv.size((ARM * 3.0, ARM * 3.0)));
                    p.rect_stroke(cross, 4.0, stroke, StrokeKind::Outside);
                }
                text_color = if held {
                    Color32::BLACK
                } else {
                    Color32::from_gray(225)
                };
            }
            Bumper => {
                let fill = if held {
                    theme::ACCENT
                } else if resp.hovered() {
                    Color32::from_rgb(170, 174, 182)
                } else {
                    SHADE
                };
                p.rect(full, 18.0, fill, stroke, StrokeKind::Middle);
                text_at = rect.center();
                text_color = if held { Color32::BLACK } else { LINE };
            }
            Trigger => {
                p.rect(rect, 6.0, key, stroke, StrokeKind::Middle);
                let pull = live.trigger(ctl.source);
                if pull > 0.02 {
                    let mut bar = rect.shrink(2.0);
                    bar.min.y = bar.max.y - 3.0;
                    bar.max.x = bar.min.x + bar.width() * pull;
                    p.rect_filled(bar, 1.0, theme::ACCENT);
                }
            }
            Stick => {
                let r = rect.width() / 2.0;
                p.circle(centre, r, Color32::WHITE, stroke);
                p.circle_stroke(centre, r * 0.86, Stroke::new(1.0, SHADE));
                let side = if ctl.source == "joystick" {
                    "left_stick"
                } else {
                    "right_stick"
                };
                let (x, y) = live.axis(side).unwrap_or((0.0, 0.0));
                let cap = centre + vec2(x, -y) * r * 0.3;
                let cap_fill = if held { theme::ACCENT } else { WELL };
                p.circle(cap, r * 0.62, cap_fill, edge);
                let ring = if resp.hovered() { KEY_HOVER } else { KEY };
                p.circle(cap, r * 0.44, ring, Stroke::new(1.0, LINE));
            }
            Trackpad => {
                let line = if held {
                    Stroke::new(2.5, theme::ACCENT)
                } else {
                    stroke
                };
                let fill = if resp.hovered() {
                    Color32::from_rgb(210, 213, 219)
                } else {
                    SHADE
                };
                p.rect(rect, 16.0, fill, line, StrokeKind::Middle);
                p.circle_stroke(
                    rect.center(),
                    rect.width() * 0.36,
                    Stroke::new(1.0, Color32::from_rgb(170, 174, 182)),
                );
                p.circle_filled(rect.center(), 2.0, Color32::from_rgb(150, 154, 162));
                let pad = if ctl.source == "left_trackpad" {
                    "left_pad"
                } else {
                    "right_pad"
                };
                if let Some((x, y)) = live.touch(pad) {
                    let dot = rect.center() + vec2(x, -y) * rect.width() / 2.0;
                    p.circle(dot, 6.0, theme::ACCENT, Stroke::new(1.0, LINE));
                }
            }
        }
        if !ctl.label.is_empty() {
            let px = match ctl.shape {
                Round if ctl.label.len() == 1 => 17.0,
                Arm => 10.0,
                _ => 12.0,
            };
            p.text(
                text_at,
                Align2::CENTER_CENTER,
                ctl.label,
                cv.font(px),
                text_color,
            );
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
    dpad_cross(&p, &cv, edge);
    // Steam button, not mappable.
    p.circle(cv.at((0.5, 0.175)), cv.len(0.022), WELL, edge);
    p.text(
        cv.at((0.5, 0.175)),
        Align2::CENTER_CENTER,
        "⊙",
        cv.font(13.0),
        Color32::from_gray(210),
    );
    for (i, ctl) in CONTROLS.iter().enumerate() {
        if ctl.shape != Bumper {
            draw(ctl, i);
        }
    }
    gyro_box(ui, &p, &cv, live);
    p.text(
        cv.at((0.5, 0.695)),
        Align2::CENTER_CENTER,
        "L4/L5 and R4/R5 are the back grips",
        cv.font(11.0),
        Color32::GRAY,
    );
    clicked
}
