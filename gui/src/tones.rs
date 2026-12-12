//! Haptic tuner: actuators, feel, tones.

use std::time::{Duration, Instant};

use aurelia_input::settings::Settings;
use egui::{Key, RichText, Ui};
use serde_json::json;

use crate::conn::Conn;
use crate::theme;

const MIN_HZ: f32 = 50.0;
const MAX_HZ: f32 = 8000.0;
const NOTES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Nearest note and cents off.
pub fn note_name(hz: f32) -> String {
    let midi = 69.0 + 12.0 * (hz / 440.0).log2();
    let near = midi.round();
    let cents = ((midi - near) * 100.0).round() as i32;
    let n = near as i32;
    format!(
        "{}{} {cents:+}c",
        NOTES[n.rem_euclid(12) as usize],
        n.div_euclid(12) - 1
    )
}

/// Slider position, 0 to 1.
fn to_pos(hz: f32) -> f32 {
    (hz.clamp(MIN_HZ, MAX_HZ) / MIN_HZ).ln() / (MAX_HZ / MIN_HZ).ln()
}

fn from_pos(pos: f32) -> f32 {
    MIN_HZ * (MAX_HZ / MIN_HZ).powf(pos)
}

pub struct Tones {
    hz: f32,
    duration_ms: u16,
    gain_db: i8,
    lfo_hz: u16,
    lfo_depth: u8,
    sweep: bool,
    sweep_to: u16,
    click: bool,
    click_micros: u16,
    gap_ms: u16,
    /// Trackpad actuators that sound.
    pad_left: bool,
    pad_right: bool,
    /// Experimental raw side byte.
    raw_side: Option<u8>,
    grip_strength: f32,
    grip_ms: u32,
    /// Trackpad strength percent, left/right.
    tick_gain: [i8; 2],
    /// Trackpad tick spacing, left/right.
    tick_spacing: [f32; 2],
    /// Built-in effect or script probe.
    probe_id: u8,
    probe_gain: i8,
    play_on_release: bool,
    desktop: u16,
    gamepad: u16,
    loaded: bool,
    /// Second A/B tone, when due.
    queued: Option<(Instant, u16)>,
    status: String,
}

impl Default for Tones {
    fn default() -> Self {
        Self {
            hz: 988.0,
            duration_ms: 70,
            gain_db: -15,
            lfo_hz: 988,
            lfo_depth: 40,
            sweep: false,
            sweep_to: 1976,
            click: true,
            click_micros: 20000,
            gap_ms: 50,
            pad_left: true,
            pad_right: true,
            raw_side: None,
            grip_strength: 0.5,
            grip_ms: 300,
            tick_gain: [aurelia_input::device::STEAM_TICK_GAIN_DB; 2],
            tick_spacing: [0.15, 0.09],
            probe_id: 0,
            probe_gain: 0,
            play_on_release: true,
            desktop: 988,
            gamepad: 1976,
            loaded: false,
            queued: None,
            status: String::new(),
        }
    }
}

impl Tones {
    /// Start from the saved chime.
    fn load(&mut self, conn: &mut Conn) {
        self.loaded = true;
        let Ok(s) = conn.get::<Settings>("settings.get", json!({})) else {
            return;
        };
        let tick = s.trackpad_tick_gain_db;
        self.tick_gain = [tick.left, tick.right];
        let tick = s.tuning.haptic_tick_distance;
        self.tick_spacing = [tick.left, tick.right];
        let c = s.chime;
        self.desktop = c.desktop_hz;
        self.gamepad = c.gamepad_hz;
        self.hz = c.desktop_hz.into();
        self.duration_ms = c.duration_ms;
        self.gain_db = c.gain_db;
        self.lfo_hz = c.lfo_hz;
        self.lfo_depth = c.lfo_depth;
        self.click = c.click_micros > 0;
        if c.click_micros > 0 {
            self.click_micros = c.click_micros;
        }
        self.gap_ms = c.gap_ms;
    }

    fn current(&self) -> u16 {
        self.hz.round() as u16
    }

    /// Side value for the daemon.
    fn side(&self) -> Option<serde_json::Value> {
        if let Some(raw) = self.raw_side {
            return Some(json!(raw));
        }
        match (self.pad_left, self.pad_right) {
            (true, true) => Some(json!("both")),
            (true, false) => Some(json!("left")),
            (false, true) => Some(json!("right")),
            (false, false) => None,
        }
    }

    fn play(&mut self, conn: &mut Conn, hz: u16) {
        let Some(side) = self.side() else {
            self.status = "Pick a trackpad actuator first".into();
            return;
        };
        let mut params = json!({
            "hz": hz,
            "duration_ms": self.duration_ms,
            "gain_db": self.gain_db,
            "lfo_hz": self.lfo_hz,
            "lfo_depth": self.lfo_depth,
            "side": side,
            "click_micros": if self.click { self.click_micros } else { 0 },
            "gap_ms": self.gap_ms,
        });
        if self.sweep {
            params["sweep_to"] = json!(self.sweep_to);
        }
        self.status = match conn.call("haptics.tone", params) {
            Ok(r) if r["played"].as_u64() == Some(0) => "No controller to play on".into(),
            Ok(r) => format!(
                "Sent {hz} Hz ({}): {}",
                note_name(hz.into()),
                r["report"].as_str().unwrap_or("")
            ),
            Err(e) => e,
        };
    }

    fn set_hz(&mut self, hz: f32) {
        self.hz = hz.clamp(20.0, 20000.0);
    }

    /// Change pitch and hear it.
    fn nudge(&mut self, conn: &mut Conn, hz: f32) {
        self.set_hz(hz);
        self.play(conn, self.current());
    }

    fn save_chime(&mut self, conn: &mut Conn) {
        let chime = json!({ "chime": {
            "desktop_hz": self.desktop,
            "gamepad_hz": self.gamepad,
            "duration_ms": self.duration_ms,
            "gain_db": self.gain_db,
            "lfo_hz": self.lfo_hz,
            "lfo_depth": self.lfo_depth,
            "click_micros": if self.click { self.click_micros } else { 0 },
            "gap_ms": self.gap_ms,
        }});
        self.status = match conn.call("settings.set", chime) {
            Ok(_) => "Saved as the mode chime".into(),
            Err(e) => e,
        };
    }

    pub fn ui(&mut self, ui: &mut Ui, conn: &mut Conn) {
        if !self.loaded {
            self.load(conn);
        }
        if let Some((due, hz)) = self.queued {
            if Instant::now() >= due {
                self.queued = None;
                self.play(conn, hz);
            } else {
                ui.ctx().request_repaint_after(due - Instant::now());
            }
        }
        self.keys(ui, conn);
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Haptic Tuner");
            ui.label(
                RichText::new(
                    "Feel the actuators, tune trackpad haptics and pick mode chimes by ear.",
                )
                .color(egui::Color32::GRAY),
            );
            ui.add_space(8.0);
            self.actuators(ui, conn);
            ui.add_space(10.0);
            self.pitch(ui, conn);
            ui.add_space(8.0);
            self.shape(ui);
            ui.add_space(8.0);
            ui.separator();
            self.slots(ui, conn);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("▶ Play  (Space)").clicked() {
                    self.play(conn, self.current());
                }
                if ui.button("A/B both slots").clicked() {
                    self.play(conn, self.desktop);
                    self.queued = Some((Instant::now() + Duration::from_millis(800), self.gamepad));
                }
                if ui
                    .button(RichText::new("Save as mode chime").color(theme::ACCENT))
                    .on_hover_text("Desktop and gamepad pitch plus the shape above")
                    .clicked()
                {
                    self.save_chime(conn);
                }
                if ui.button("Reload saved").clicked() {
                    self.load(conn);
                }
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(&self.status)
                    .small()
                    .color(egui::Color32::GRAY),
            );
            ui.label(
                RichText::new("Keys: Space plays, ←/→ ±1 Hz, ↑/↓ ±1 semitone")
                    .small()
                    .color(egui::Color32::GRAY),
            );
        });
    }

    /// Shortcuts when no field has focus.
    fn keys(&mut self, ui: &Ui, conn: &mut Conn) {
        if ui.ctx().memory(|m| m.focused().is_some()) {
            return;
        }
        let semi = 2f32.powf(1.0 / 12.0);
        let (space, left, right, up, down) = ui.input(|i| {
            (
                i.key_pressed(Key::Space),
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::ArrowRight),
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::ArrowDown),
            )
        });
        if space {
            self.play(conn, self.current());
        }
        if left {
            self.nudge(conn, self.hz - 1.0);
        }
        if right {
            self.nudge(conn, self.hz + 1.0);
        }
        if up {
            self.nudge(conn, self.hz * semi);
        }
        if down {
            self.nudge(conn, self.hz / semi);
        }
    }

    fn pitch(&mut self, ui: &mut Ui, conn: &mut Conn) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Frequency").strong());
            let mut hz = self.hz;
            let r = ui.add(
                egui::DragValue::new(&mut hz)
                    .range(20.0..=20000.0)
                    .speed(1.0)
                    .max_decimals(0)
                    .suffix(" Hz"),
            );
            if r.changed() {
                self.set_hz(hz);
            }
            if r.lost_focus() {
                self.play(conn, self.current());
            }
            ui.label(
                RichText::new(note_name(self.hz))
                    .size(18.0)
                    .color(theme::ACCENT),
            );
        });
        let mut pos = to_pos(self.hz);
        let width = ui.available_width().min(640.0);
        ui.spacing_mut().slider_width = width;
        let r = ui.add(egui::Slider::new(&mut pos, 0.0..=1.0).show_value(false));
        if r.changed() {
            self.set_hz(from_pos(pos));
        }
        if self.play_on_release && r.drag_stopped() {
            self.play(conn, self.current());
        }
        ui.horizontal(|ui| {
            let semi = 2f32.powf(1.0 / 12.0);
            let cent10 = 2f32.powf(0.1 / 12.0);
            let ratios = [
                ("−oct", 0.5),
                ("−semi", 1.0 / semi),
                ("−10c", 1.0 / cent10),
                ("+10c", cent10),
                ("+semi", semi),
                ("+oct", 2.0),
            ];
            for (label, k) in ratios {
                if ui.button(label).clicked() {
                    self.nudge(conn, self.hz * k);
                }
            }
            ui.separator();
            for d in [-10.0, -1.0, 1.0, 10.0] {
                if ui.button(format!("{d:+} Hz")).clicked() {
                    self.nudge(conn, self.hz + d);
                }
            }
        });
    }

    fn shape(&mut self, ui: &mut Ui) {
        egui::Grid::new("tone-shape")
            .num_columns(4)
            .spacing([18.0, 8.0])
            .show(ui, |ui| {
                ui.label("Length");
                ui.add(
                    egui::DragValue::new(&mut self.duration_ms)
                        .range(1..=5000)
                        .suffix(" ms"),
                );
                ui.label("Volume");
                ui.add(
                    egui::DragValue::new(&mut self.gain_db)
                        .range(-60..=20)
                        .suffix(" dB"),
                );
                ui.end_row();
                ui.label("Wobble rate");
                ui.add(
                    egui::DragValue::new(&mut self.lfo_hz)
                        .range(0..=1000)
                        .suffix(" Hz"),
                );
                ui.label("Wobble depth");
                ui.add(egui::DragValue::new(&mut self.lfo_depth).range(0..=255));
                ui.end_row();
                ui.checkbox(&mut self.sweep, "Sweep to");
                ui.add_enabled(
                    self.sweep,
                    egui::DragValue::new(&mut self.sweep_to)
                        .range(50..=20000)
                        .suffix(" Hz"),
                );
                ui.end_row();
                ui.checkbox(&mut self.click, "Click first");
                ui.add_enabled(
                    self.click,
                    egui::DragValue::new(&mut self.click_micros)
                        .range(0..=65535)
                        .speed(100.0)
                        .suffix(" µs"),
                );
                ui.label("Gap");
                ui.add_enabled(
                    self.click,
                    egui::DragValue::new(&mut self.gap_ms)
                        .range(0..=1000)
                        .suffix(" ms"),
                );
                ui.end_row();
                ui.checkbox(&mut self.play_on_release, "Play on slider release");
                ui.end_row();
            });
    }

    fn rumble(&mut self, conn: &mut Conn, low: f32, high: f32) {
        let params = json!({ "low": low, "high": high, "ms": self.grip_ms });
        self.status = match conn.call("haptics.rumble", params) {
            Ok(r) if r["played"].as_u64() == Some(0) => "No controller to rumble".into(),
            Ok(_) => format!("Grip rumble low {low:.2}, high {high:.2}"),
            Err(e) => e,
        };
    }

    /// Command or script by number.
    fn probe(&mut self, conn: &mut Conn, method: &str) {
        let side = self.side().unwrap_or(json!("both"));
        let params = json!({ "id": self.probe_id, "side": side, "gain_db": self.probe_gain });
        self.status = match conn.call(method, params) {
            Ok(r) if r["played"].as_u64() == Some(0) => "No controller to play on".into(),
            Ok(r) => format!("Sent {}", r["report"].as_str().unwrap_or("")),
            Err(e) => e,
        };
    }

    /// Strength and spacing per trackpad.
    fn feel(&mut self, ui: &mut Ui, conn: &mut Conn) {
        ui.add_space(6.0);
        ui.label(RichText::new("Trackpad feel").strong());
        ui.horizontal_top(|ui| {
            for (i, (name, key)) in [("Left trackpad", "left"), ("Right trackpad", "right")]
                .into_iter()
                .enumerate()
            {
                ui.push_id(key, |ui| {
                    ui.vertical(|ui| self.feel_box(ui, conn, i, name, key))
                });
            }
        });
    }

    /// One trackpad's strength and spacing.
    fn feel_box(&mut self, ui: &mut Ui, conn: &mut Conn, i: usize, name: &str, key: &str) {
        egui::Frame::group(ui.style())
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.set_width(FEEL_WIDTH);
                ui.spacing_mut().slider_width = FEEL_WIDTH - 90.0;
                ui.label(RichText::new(name).strong());
                ui.add_space(4.0);
                ui.label("Tick strength (Steam: −7 dB, −40 = off)");
                let r = ui.add(
                    egui::Slider::new(&mut self.tick_gain[i], TICK_GAIN_OFF..=TICK_GAIN_MAX)
                        .suffix(" dB"),
                );
                let strength_done = r.drag_stopped() || (r.changed() && !r.dragged());
                ui.add_space(6.0);
                ui.label("Tick spacing (pad travel)");
                let r = ui
                    .add(egui::Slider::new(&mut self.tick_spacing[i], 0.02..=1.0).max_decimals(2));
                let spacing_done = r.drag_stopped() || (r.changed() && !r.dragged());
                ui.add_space(6.0);
                let test = ui
                    .button("▶ Test tick")
                    .on_hover_text("One medium tick at this strength")
                    .clicked();
                if strength_done {
                    let patch = json!({ "trackpad_tick_gain_db": { key: self.tick_gain[i] } });
                    self.status = save(conn, patch, "tick strength");
                }
                if spacing_done {
                    let patch = json!({ "tuning": { "haptic_tick_distance": {
                        key: (self.tick_spacing[i] * 100.0).round() / 100.0
                    } } });
                    self.status = save(conn, patch, "tick spacing");
                }
                let gain = tick_gain_db(2, self.tick_gain[i]);
                if let Some(gain) = gain.filter(|_| strength_done || test) {
                    let params = json!({
                        "id": aurelia_input::device::HAPTIC_TICK,
                        "side": key,
                        "gain_db": gain,
                    });
                    if let Err(e) = conn.call("haptics.command", params) {
                        self.status = e;
                    }
                }
            });
    }

    /// The four LRAs, as cards.
    fn actuators(&mut self, ui: &mut Ui, conn: &mut Conn) {
        ui.label(RichText::new("Actuators").strong());
        ui.label(
            RichText::new(
                "Four LRAs: one under each trackpad for tones and clicks, \
                 one in each grip for rumble.",
            )
            .small()
            .color(egui::Color32::GRAY),
        );
        ui.add_space(4.0);
        let raw = self.raw_side.is_some();
        ui.horizontal(|ui| {
            let strength = self.grip_strength;
            if grip_card(ui, "Left grip", "rumble · low motor") {
                self.rumble(conn, strength, 0.0);
            }
            pad_card(ui, "Left trackpad", &mut self.pad_left, raw);
            pad_card(ui, "Right trackpad", &mut self.pad_right, raw);
            if grip_card(ui, "Right grip", "rumble · high motor") {
                self.rumble(conn, 0.0, strength);
            }
        });
        self.feel(ui, conn);
        ui.horizontal(|ui| {
            ui.label("Grip test");
            ui.add(egui::Slider::new(&mut self.grip_strength, 0.05..=1.0).text("strength"));
            ui.add(
                egui::DragValue::new(&mut self.grip_ms)
                    .range(20..=5000)
                    .suffix(" ms"),
            );
            if ui.button("Both grips").clicked() {
                let k = self.grip_strength;
                self.rumble(conn, k, k);
            }
        });
        ui.horizontal(|ui| {
            let mut on = raw;
            if ui
                .checkbox(&mut on, "Raw side byte")
                .on_hover_text(
                    "Experimental: try other actuator addresses; 1 left, 2 right, 3 both",
                )
                .changed()
            {
                self.raw_side = on.then_some(3);
            }
            if let Some(b) = self.raw_side.as_mut() {
                ui.add(
                    egui::DragValue::new(b)
                        .range(0..=255)
                        .hexadecimal(2, false, true),
                );
                ui.label(
                    RichText::new(format!("0b{b:08b}"))
                        .monospace()
                        .color(egui::Color32::GRAY),
                );
            }
        });
        ui.horizontal(|ui| {
            ui.label("Built-in effect").on_hover_text(
                "Experimental: the controller's stored effects (0x82) and scripts (0x85)",
            );
            ui.add(
                egui::DragValue::new(&mut self.probe_id)
                    .range(0..=255)
                    .prefix("#"),
            );
            ui.add(
                egui::DragValue::new(&mut self.probe_gain)
                    .range(-60..=20)
                    .suffix(" dB"),
            );
            if ui.button("▶ Command").clicked() {
                self.probe(conn, "haptics.command");
            }
            if ui.button("▶ Script").clicked() {
                self.probe(conn, "haptics.script");
            }
        });
    }

    fn slots(&mut self, ui: &mut Ui, conn: &mut Conn) {
        egui::Grid::new("tone-slots")
            .num_columns(3)
            .spacing([18.0, 8.0])
            .show(ui, |ui| {
                for gamepad in [false, true] {
                    let (name, hz) = if gamepad {
                        ("Gamepad", self.gamepad)
                    } else {
                        ("Desktop", self.desktop)
                    };
                    ui.label(RichText::new(name).strong());
                    ui.label(format!("{hz} Hz  {}", note_name(hz.into())));
                    ui.horizontal(|ui| {
                        if ui.button("Store current").clicked() {
                            let cur = self.current();
                            if gamepad {
                                self.gamepad = cur;
                            } else {
                                self.desktop = cur;
                            }
                        }
                        if ui.button("Load").clicked() {
                            self.set_hz(hz.into());
                        }
                        if ui.button("Play").clicked() {
                            self.play(conn, hz);
                        }
                    });
                    ui.end_row();
                }
            });
    }
}

use aurelia_input::device::{TICK_GAIN_MAX, TICK_GAIN_OFF, tick_gain_db};

const CARD: egui::Vec2 = egui::vec2(150.0, 64.0);
/// Width of one trackpad box.
const FEEL_WIDTH: f32 = 330.0;

/// Toggle card for a trackpad LRA.
fn pad_card(ui: &mut Ui, name: &str, on: &mut bool, raw: bool) {
    let active = *on && !raw;
    let frame = egui::Frame::group(ui.style()).stroke(egui::Stroke::new(
        if active { 2.0 } else { 1.0 },
        if active {
            theme::ACCENT
        } else {
            ui.visuals().widgets.noninteractive.bg_stroke.color
        },
    ));
    let resp = frame
        .show(ui, |ui| {
            ui.set_width(CARD.x);
            ui.set_min_height(CARD.y);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(name).strong());
                ui.label(
                    RichText::new("tones · clicks")
                        .small()
                        .color(egui::Color32::GRAY),
                );
                let text = match (raw, *on) {
                    (true, _) => "raw byte in use",
                    (false, true) => "● plays",
                    (false, false) => "○ off",
                };
                ui.label(RichText::new(text).color(if active {
                    theme::ACCENT
                } else {
                    egui::Color32::GRAY
                }));
            });
        })
        .response
        .interact(egui::Sense::click())
        .on_hover_text("Click to include or leave out");
    if resp.clicked() && !raw {
        *on = !*on;
    }
}

/// Grip LRA card; true tests it.
fn grip_card(ui: &mut Ui, name: &str, role: &str) -> bool {
    let mut test = false;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(CARD.x);
        ui.set_min_height(CARD.y);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(name).strong());
            ui.label(RichText::new(role).small().color(egui::Color32::GRAY));
            test = ui.small_button("▶ Test").clicked();
        });
    });
    test
}

/// Patch settings; status text back.
fn save(conn: &mut Conn, patch: serde_json::Value, what: &str) -> String {
    match conn.call("settings.set", patch) {
        Ok(_) => format!("Saved {what}"),
        Err(e) => e,
    }
}
