//! Gyro attitude and its 3D view.

use std::cell::Cell;
use std::time::Instant;

use egui::epaint::{Mesh, Vertex};
use egui::{Color32, Painter, Pos2, Rect, Stroke, TextureId, pos2, vec2};
use serde_json::Value;

/// Aurelia logo golds, light to dark.
pub const GOLD: Color32 = Color32::from_rgb(203, 154, 52);
pub const GOLD_DARK: Color32 = Color32::from_rgb(131, 98, 31);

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

/// Draw edges and logo inside rect.
pub fn draw(p: &Painter, rect: Rect, att: &Attitude, logo: TextureId) {
    let scale = rect.width() * 0.36;
    let centre = rect.center();
    let project = |v: V3| -> (Pos2, f32) {
        let v = to_view(att, [v[0] * HALF[0], v[1] * HALF[1], v[2] * HALF[2]]);
        // Mild perspective, camera at +z.
        let k = 4.0 / (4.0 - v[2]);
        (centre + vec2(v[0], -v[1]) * scale * k, v[2])
    };
    let colour = if att.seen { GOLD } else { GOLD_DARK };
    // Logo on the top face.
    let up = to_view(att, [0.0, 1.0, 0.0])[2] > 0.0;
    let tint = if up {
        colour
    } else {
        colour.gamma_multiply(0.35)
    };
    let mut mesh = Mesh::with_texture(logo);
    let span = HALF[2] * 0.85 / HALF[0] * 0.3;
    for (x, z, u, v) in [
        (-span, -span, 0.0, 0.0),
        (span, -span, 1.0, 0.0),
        (span, span, 1.0, 1.0),
        (-span, span, 0.0, 1.0),
    ] {
        let (pos, _) = project([x, 1.0, z / HALF[2] * HALF[0]]);
        mesh.vertices.push(Vertex {
            pos,
            uv: pos2(u, v),
            color: tint,
        });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
    // All twelve edges; hidden ones dim.
    let facing = |axis: usize, sign: f32| {
        let mut n = [0.0; 3];
        n[axis] = sign;
        to_view(att, n)[2] > 0.0
    };
    for i in 0..8 {
        for axis in 0..3 {
            let bit = 1 << axis;
            if i & bit != 0 {
                continue;
            }
            let (c, d) = (corner(i), corner(i | bit));
            let seen = (0..3).filter(|&o| o != axis).any(|o| facing(o, c[o]));
            let stroke = if seen {
                Stroke::new(1.8, colour)
            } else {
                Stroke::new(1.0, colour.gamma_multiply(0.35))
            };
            p.line_segment([project(c).0, project(d).0], stroke);
        }
    }
}

/// Unit cube corner by bits.
fn corner(i: usize) -> V3 {
    let s = |bit: usize| if i & bit == 0 { -1.0 } else { 1.0 };
    [s(1), s(2), s(4)]
}

/// Steam logo texture, loaded once.
pub fn logo_texture(ctx: &egui::Context) -> TextureId {
    let id = egui::Id::unique("steam-logo-texture");
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return tex.id();
    }
    let alpha = include_bytes!("../assets/steam_logo_256.a8");
    let pixels = alpha
        .iter()
        .map(|&a| Color32::from_white_alpha(a))
        .collect();
    let image = egui::ColorImage::new([256, 256], pixels);
    let tex = ctx.load_texture("steam-logo", image, egui::TextureOptions::LINEAR);
    let tex_id = tex.id();
    ctx.data_mut(|d| d.insert_temp(id, tex));
    tex_id
}

/// Logo tinted inside a circle.
pub fn steam_badge(p: &Painter, centre: Pos2, r: f32, logo: TextureId, tint: Color32) {
    let rect = Rect::from_center_size(centre, vec2(r, r) * 2.0);
    p.image(
        logo,
        rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        tint,
    );
}
