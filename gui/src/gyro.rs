//! Gyro attitude and its 3D view.

use std::cell::Cell;
use std::time::Instant;

use egui::epaint::PathShape;
use egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2, vec2};
use serde_json::Value;

/// Aurelia logo golds, light to dark.
pub const GOLD: Color32 = Color32::from_rgb(203, 154, 52);
pub const GOLD_MID: Color32 = Color32::from_rgb(166, 126, 40);
pub const GOLD_DARK: Color32 = Color32::from_rgb(131, 98, 31);
pub const GOLD_EDGE: Color32 = Color32::from_rgb(146, 108, 34);

/// Accel trust per update.
const BLEND: f32 = 0.15;
/// Yaw drift back to centre.
const YAW_RETURN: f32 = 0.985;

/// Controller orientation, radians.
#[derive(Default)]
pub struct Attitude {
    pub pitch: f32,
    pub roll: f32,
    pub yaw: f32,
    pub seen: bool,
    last: Option<Instant>,
    recenter: Cell<bool>,
}

impl Attitude {
    /// Feed one `state` pad.
    pub fn update(&mut self, pad: &Value) {
        let Some((accel, gyro)) = motion(pad) else {
            return;
        };
        let now = Instant::now();
        let dt = self
            .last
            .map_or(0.0, |t| now.duration_since(t).as_secs_f32().min(0.1));
        self.last = Some(now);
        let [ax, ay, az] = accel;
        let tilt_pitch = (-az).atan2(ay);
        let tilt_roll = (-ax).atan2(ay);
        if !self.seen {
            (self.pitch, self.roll) = (tilt_pitch, tilt_roll);
            self.seen = true;
        }
        // Gyro short term, gravity long term.
        let pitch = self.pitch + gyro[0] * dt;
        let roll = self.roll - gyro[2] * dt;
        self.pitch = pitch + (tilt_pitch - pitch) * BLEND;
        self.roll = roll + (tilt_roll - roll) * BLEND;
        self.yaw += gyro[1] * dt;
        if gyro[1].abs() < 0.05 {
            self.yaw *= YAW_RETURN;
        }
        if self.recenter.take() {
            self.yaw = 0.0;
        }
    }

    pub fn recenter(&self) {
        self.recenter.set(true);
    }
}

fn motion(pad: &Value) -> Option<([f32; 3], [f32; 3])> {
    let m = pad.get("motion")?;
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

type V3 = [f32; 3];

fn rot_x(v: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    [v[0], v[1] * c - v[2] * s, v[1] * s + v[2] * c]
}

fn rot_y(v: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    [v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c]
}

fn rot_z(v: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]]
}

/// Camera looks down a little.
const VIEW_TILT: f32 = 0.8;

/// Body to view space.
fn to_view(att: &Attitude, v: V3) -> V3 {
    let w = rot_y(rot_x(rot_z(v, -att.roll), att.pitch), att.yaw);
    rot_x(w, VIEW_TILT)
}

/// Slab half sizes: wide, thin, deep.
const HALF: V3 = [1.0, 0.2, 0.62];

/// Faces: normal and four corners.
const FACES: [(V3, [V3; 4]); 6] = [
    (
        [0.0, 1.0, 0.0],
        [[-1., 1., 1.], [1., 1., 1.], [1., 1., -1.], [-1., 1., -1.]],
    ),
    (
        [0.0, -1.0, 0.0],
        [
            [-1., -1., -1.],
            [1., -1., -1.],
            [1., -1., 1.],
            [-1., -1., 1.],
        ],
    ),
    (
        [1.0, 0.0, 0.0],
        [[1., -1., 1.], [1., -1., -1.], [1., 1., -1.], [1., 1., 1.]],
    ),
    (
        [-1.0, 0.0, 0.0],
        [
            [-1., -1., -1.],
            [-1., -1., 1.],
            [-1., 1., 1.],
            [-1., 1., -1.],
        ],
    ),
    (
        [0.0, 0.0, 1.0],
        [[-1., -1., 1.], [1., -1., 1.], [1., 1., 1.], [-1., 1., 1.]],
    ),
    (
        [0.0, 0.0, -1.0],
        [
            [1., -1., -1.],
            [-1., -1., -1.],
            [-1., 1., -1.],
            [1., 1., -1.],
        ],
    ),
];

/// Draw the slab inside rect.
pub fn draw(p: &Painter, rect: Rect, att: &Attitude) {
    let scale = rect.width() * 0.36;
    let centre = rect.center();
    let project = |v: V3| -> Pos2 {
        let v = to_view(att, [v[0] * HALF[0], v[1] * HALF[1], v[2] * HALF[2]]);
        // Mild perspective, camera at +z.
        let k = 4.0 / (4.0 - v[2]);
        centre + vec2(v[0], -v[1]) * scale * k
    };
    // Shadow on the floor.
    p.add(egui::Shape::ellipse_filled(
        centre + vec2(0.0, rect.height() * 0.36),
        vec2(scale * 0.95, scale * 0.16),
        Color32::from_black_alpha(90),
    ));
    let light = normalize([-0.3, 0.8, 0.6]);
    for (i, (normal, corners)) in FACES.iter().enumerate() {
        let n = to_view(att, *normal);
        if n[2] <= 0.0 {
            continue;
        }
        let base = match i {
            0 => GOLD,
            1 => GOLD_DARK,
            4 | 5 => GOLD_MID,
            _ => GOLD_EDGE,
        };
        let shade = 0.55 + 0.45 * dot(n, light).max(0.0);
        let fill = scaled(base, shade);
        let pts: Vec<Pos2> = corners.iter().map(|&c| project(c)).collect();
        p.add(PathShape::convex_polygon(
            pts,
            fill,
            Stroke::new(1.2, scaled(GOLD_DARK, 0.6)),
        ));
        if i == 0 {
            // Steam logo marks the top.
            let map = |v: Vec2| project([v.x * 0.5, 1.0, v.y * 0.5 / HALF[2]]);
            steam_logo(p, &map, Color32::from_rgb(20, 16, 8), 1.6);
        }
        if i == 5 {
            // Trigger edge marks the front.
            let a = project([-0.6, 0.55, -1.0]);
            let b = project([0.6, 0.55, -1.0]);
            p.line_segment([a, b], Stroke::new(2.0, scaled(GOLD, 1.25)));
        }
    }
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize(v: V3) -> V3 {
    let l = dot(v, v).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

fn scaled(c: Color32, k: f32) -> Color32 {
    let f = |x: u8| ((x as f32 * k).round().clamp(0.0, 255.0)) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

/// Points around a circle, mapped.
fn ring(map: &dyn Fn(Vec2) -> Pos2, at: Vec2, r: f32) -> Vec<Pos2> {
    (0..28)
        .map(|i| {
            let a = i as f32 / 28.0 * std::f32::consts::TAU;
            map(at + vec2(a.cos(), a.sin()) * r)
        })
        .collect()
}

/// Steam logo in unit-circle coordinates.
pub fn steam_logo(p: &Painter, map: &dyn Fn(Vec2) -> Pos2, color: Color32, width: f32) {
    let big = vec2(0.30, -0.22);
    let small = vec2(-0.42, 0.34);
    p.add(PathShape::closed_line(
        ring(map, big, 0.34),
        Stroke::new(width * 1.3, color),
    ));
    p.add(PathShape::convex_polygon(
        ring(map, big, 0.19),
        color,
        Stroke::NONE,
    ));
    p.add(PathShape::closed_line(
        ring(map, small, 0.17),
        Stroke::new(width, color),
    ));
    // Tapered rod, small to big.
    let dir = (big - small).normalized();
    let side = vec2(-dir.y, dir.x);
    let rod = [
        small + side * 0.05,
        big - dir * 0.30 + side * 0.13,
        big - dir * 0.30 - side * 0.13,
        small - side * 0.05,
    ];
    p.add(PathShape::convex_polygon(
        rod.iter().map(|&v| map(v)).collect(),
        color,
        Stroke::NONE,
    ));
}

/// Flat logo inside a circle.
pub fn steam_badge(p: &Painter, centre: Pos2, r: f32, fill: Color32, line: Color32, width: f32) {
    p.circle(centre, r, fill, Stroke::new(width, line));
    let map = |v: Vec2| centre + v * r * 0.82;
    steam_logo(p, &map, line, width.max(1.4));
}
