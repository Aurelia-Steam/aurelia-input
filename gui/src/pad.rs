//! Live controller picture, clickable.

use std::collections::HashSet;

use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};
use serde_json::Value;

use crate::theme;

/// Height per unit of width.
const ASPECT: f32 = 0.64;

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Button,
    Pill,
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

/// Steam Controller (2026) controls.
pub const CONTROLS: &[Control] = &[
    c(
        "left_trigger",
        Some("click"),
        "LT",
        Trigger,
        (0.20, 0.035),
        (0.15, 0.045),
    ),
    c(
        "right_trigger",
        Some("click"),
        "RT",
        Trigger,
        (0.80, 0.035),
        (0.15, 0.045),
    ),
    c(
        "switch",
        Some("left_bumper"),
        "LB",
        Pill,
        (0.20, 0.095),
        (0.19, 0.035),
    ),
    c(
        "switch",
        Some("right_bumper"),
        "RB",
        Pill,
        (0.80, 0.095),
        (0.19, 0.035),
    ),
    c(
        "dpad",
        Some("dpad_north"),
        "▲",
        Button,
        (0.165, 0.215),
        (0.036, 0.036),
    ),
    c(
        "dpad",
        Some("dpad_south"),
        "▼",
        Button,
        (0.165, 0.295),
        (0.036, 0.036),
    ),
    c(
        "dpad",
        Some("dpad_west"),
        "◀",
        Button,
        (0.125, 0.255),
        (0.036, 0.036),
    ),
    c(
        "dpad",
        Some("dpad_east"),
        "▶",
        Button,
        (0.205, 0.255),
        (0.036, 0.036),
    ),
    c("joystick", None, "L", Stick, (0.32, 0.255), (0.10, 0.10)),
    c(
        "right_joystick",
        None,
        "R",
        Stick,
        (0.68, 0.255),
        (0.10, 0.10),
    ),
    c(
        "button_diamond",
        Some("button_y"),
        "Y",
        Button,
        (0.835, 0.21),
        (0.04, 0.04),
    ),
    c(
        "button_diamond",
        Some("button_a"),
        "A",
        Button,
        (0.835, 0.30),
        (0.04, 0.04),
    ),
    c(
        "button_diamond",
        Some("button_x"),
        "X",
        Button,
        (0.79, 0.255),
        (0.04, 0.04),
    ),
    c(
        "button_diamond",
        Some("button_b"),
        "B",
        Button,
        (0.88, 0.255),
        (0.04, 0.04),
    ),
    c(
        "switch",
        Some("button_menu"),
        "⧉",
        Pill,
        (0.43, 0.20),
        (0.05, 0.03),
    ),
    c(
        "switch",
        Some("button_escape"),
        "≡",
        Pill,
        (0.57, 0.20),
        (0.05, 0.03),
    ),
    c(
        "switch",
        Some("button_capture"),
        "…",
        Pill,
        (0.50, 0.335),
        (0.05, 0.03),
    ),
    c(
        "left_trackpad",
        None,
        "",
        Trackpad,
        (0.29, 0.455),
        (0.15, 0.15),
    ),
    c(
        "right_trackpad",
        None,
        "",
        Trackpad,
        (0.71, 0.455),
        (0.15, 0.15),
    ),
    c(
        "switch",
        Some("button_back_left_upper"),
        "L4",
        Pill,
        (0.06, 0.38),
        (0.06, 0.035),
    ),
    c(
        "switch",
        Some("button_back_left"),
        "L5",
        Pill,
        (0.09, 0.47),
        (0.06, 0.035),
    ),
    c(
        "switch",
        Some("button_back_right_upper"),
        "R4",
        Pill,
        (0.94, 0.38),
        (0.06, 0.035),
    ),
    c(
        "switch",
        Some("button_back_right"),
        "R5",
        Pill,
        (0.91, 0.47),
        (0.06, 0.035),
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
}

fn place(frame: Rect, (x, y): (f32, f32)) -> Pos2 {
    frame.min + vec2(x * frame.width(), y * frame.width())
}

fn size(frame: Rect, (w, h): (f32, f32)) -> Vec2 {
    vec2(w * frame.width(), h * frame.width())
}

/// Draw; returns the clicked control.
pub fn show(ui: &mut Ui, live: &Live, selected: Option<&str>) -> Option<Control> {
    let width = ui.available_width().min(620.0);
    let (frame, _) = ui.allocate_exact_size(vec2(width, width * ASPECT), Sense::hover());
    let p = ui.painter_at(frame.expand(4.0));
    let body_fill = Color32::from_rgb(38, 40, 46);
    let edge = Stroke::new(1.5, Color32::from_rgb(78, 82, 92));
    // Body plus grips.
    let body = Rect::from_min_max(place(frame, (0.07, 0.12)), place(frame, (0.93, 0.50)));
    for grip in [(0.20, 0.47), (0.80, 0.47)] {
        p.circle(place(frame, grip), 0.16 * frame.width(), body_fill, edge);
    }
    p.rect(
        body,
        CornerRadius::same(40),
        body_fill,
        edge,
        StrokeKind::Inside,
    );
    for grip in [(0.20, 0.47), (0.80, 0.47)] {
        p.circle_filled(place(frame, grip), 0.16 * frame.width() - 1.5, body_fill);
    }
    // Steam button, not mappable.
    p.circle(
        place(frame, (0.5, 0.255)),
        0.026 * frame.width(),
        Color32::from_rgb(28, 30, 34),
        edge,
    );
    p.text(
        place(frame, (0.5, 0.255)),
        egui::Align2::CENTER_CENTER,
        "⊙",
        egui::FontId::proportional(14.0),
        Color32::GRAY,
    );

    let mut clicked = None;
    for (i, ctl) in CONTROLS.iter().enumerate() {
        let centre = place(frame, ctl.at);
        let rect = Rect::from_center_size(centre, size(frame, ctl.size));
        let id = ui.scope_id().with(("pad-control", i));
        let resp = ui.interact(rect, id, Sense::click());
        let held = live.is_held(ctl.source, ctl.input);
        let chosen = selected == Some(ctl.source);
        let fill = if held {
            theme::ACCENT
        } else if resp.hovered() {
            Color32::from_rgb(70, 74, 84)
        } else {
            Color32::from_rgb(52, 55, 63)
        };
        let stroke = if chosen {
            Stroke::new(2.0, theme::ACCENT)
        } else {
            edge
        };
        let text_color = if held {
            Color32::BLACK
        } else {
            Color32::LIGHT_GRAY
        };
        match ctl.shape {
            Button => {
                p.circle(centre, rect.width() / 2.0, fill, stroke);
            }
            Pill | Trigger => {
                p.rect(
                    rect,
                    CornerRadius::same(8),
                    fill,
                    stroke,
                    StrokeKind::Inside,
                );
                if ctl.shape == Trigger {
                    let key = if ctl.source == "left_trigger" {
                        "left_trigger"
                    } else {
                        "right_trigger"
                    };
                    let pull = live.trigger(key);
                    if pull > 0.02 {
                        let mut bar = rect.shrink(2.0);
                        bar.max.x = bar.min.x + bar.width() * pull;
                        p.rect_filled(
                            bar,
                            CornerRadius::same(6),
                            theme::ACCENT.gamma_multiply(0.6),
                        );
                    }
                }
            }
            Stick => {
                let r = rect.width() / 2.0;
                p.circle(centre, r, Color32::from_rgb(28, 30, 34), stroke);
                let key = if ctl.source == "joystick" {
                    "left_stick"
                } else {
                    "right_stick"
                };
                let (x, y) = live.axis(key).unwrap_or((0.0, 0.0));
                let cap = centre + vec2(x, -y) * r * 0.45;
                p.circle(cap, r * 0.62, fill, edge);
            }
            Trackpad => {
                p.rect(
                    rect,
                    CornerRadius::same(14),
                    Color32::from_rgb(30, 32, 37),
                    stroke,
                    StrokeKind::Inside,
                );
                let key = if ctl.source == "left_trackpad" {
                    "left_pad"
                } else {
                    "right_pad"
                };
                if let Some((x, y)) = live.touch(key) {
                    let dot = rect.center() + vec2(x, -y) * rect.width() / 2.0;
                    p.circle_filled(dot, 6.0, theme::ACCENT);
                }
                if held {
                    p.rect_stroke(
                        rect,
                        CornerRadius::same(14),
                        Stroke::new(2.0, theme::ACCENT),
                        StrokeKind::Inside,
                    );
                }
            }
        }
        if !ctl.label.is_empty() {
            p.text(
                centre,
                egui::Align2::CENTER_CENTER,
                ctl.label,
                egui::FontId::proportional(12.0),
                text_color,
            );
        }
        if resp.clicked() {
            clicked = Some(*ctl);
        }
        resp.on_hover_text(ctl.source);
    }
    // Back grips are on the back.
    p.text(
        place(frame, (0.5, 0.58)),
        egui::Align2::CENTER_CENTER,
        "L4/L5, R4/R5: back grips",
        egui::FontId::proportional(11.0),
        Color32::GRAY,
    );
    clicked
}
