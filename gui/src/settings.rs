//! Settings page: feel, mode switch, chime.

use aurelia_input::Mode;
use aurelia_input::settings::Settings;
use egui::{RichText, Ui};
use serde_json::json;

use crate::conn::Conn;
use crate::controls::LayoutRow;

#[derive(Default)]
pub struct SettingsPage {
    settings: Option<Settings>,
    message: Option<String>,
}

/// Slider row; true when settled.
fn slider<T: egui::emath::Numeric>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    suffix: &str,
) -> bool {
    ui.label(label);
    let r = ui.add(egui::Slider::new(value, range).suffix(suffix));
    ui.end_row();
    r.drag_stopped() || (r.changed() && !r.dragged())
}

impl SettingsPage {
    pub fn refresh(&mut self, conn: &mut Conn) {
        if let Ok(s) = conn.get("settings.get", json!({})) {
            self.settings = Some(s);
        }
    }

    pub fn set_from_event(&mut self, value: &serde_json::Value) {
        if let Ok(s) = serde_json::from_value(value.clone()) {
            self.settings = Some(s);
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, conn: &mut Conn, rows: &[LayoutRow]) {
        let Some(s) = self.settings.as_mut() else {
            ui.label("Settings unavailable.");
            return;
        };
        let mut apply = false;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Feel");
            egui::Grid::new("feel")
                .num_columns(2)
                .spacing([24.0, 8.0])
                .show(ui, |ui| {
                    let t = &mut s.tuning;
                    let mut dz = t.stick_mouse_deadzone * 100.0;
                    if slider(ui, "Stick mouse deadzone", &mut dz, 0.0..=50.0, " %") {
                        apply = true;
                    }
                    t.stick_mouse_deadzone = dz / 100.0;
                    apply |= slider(
                        ui,
                        "Stick mouse speed",
                        &mut t.stick_pixels_per_second,
                        100.0..=5000.0,
                        " px/s",
                    );
                    apply |= slider(
                        ui,
                        "Trackpad mouse speed",
                        &mut t.pad_pixels,
                        50.0..=2000.0,
                        " px",
                    );
                    apply |= slider(
                        ui,
                        "Tick spacing, left trackpad",
                        &mut t.haptic_tick_distance.left,
                        0.02..=1.0,
                        "",
                    );
                    apply |= slider(
                        ui,
                        "Tick spacing, right trackpad",
                        &mut t.haptic_tick_distance.right,
                        0.02..=1.0,
                        "",
                    );
                    apply |= slider(
                        ui,
                        "Scroll wheel step",
                        &mut t.scroll_step_degrees,
                        3.0..=90.0,
                        "°",
                    );
                    apply |= slider(
                        ui,
                        "Trackpad click pulse",
                        &mut s.click_pulse_micros,
                        0..=65535,
                        " µs",
                    );
                });
            ui.add_space(12.0);
            ui.heading("Modes");
            egui::Grid::new("modes")
                .num_columns(2)
                .spacing([24.0, 8.0])
                .show(ui, |ui| {
                    apply |= slider(
                        ui,
                        "Hold ≡ to switch",
                        &mut s.mode_hold_seconds,
                        0.2..=3.0,
                        " s",
                    );
                    ui.label("Start in");
                    ui.horizontal(|ui| {
                        apply |= ui
                            .selectable_value(&mut s.start_mode, Mode::Gamepad, "Gamepad")
                            .clicked();
                        apply |= ui
                            .selectable_value(&mut s.start_mode, Mode::Desktop, "Desktop")
                            .clicked();
                    });
                    ui.end_row();
                    ui.label("Desktop layout");
                    let name = rows
                        .iter()
                        .find(|r| r.id == s.desktop_layout)
                        .map_or(s.desktop_layout.clone(), |r| r.name.clone());
                    egui::ComboBox::from_id_salt("desktop-layout")
                        .selected_text(name)
                        .show_ui(ui, |ui| {
                            for r in rows {
                                if ui
                                    .selectable_label(s.desktop_layout == r.id, &r.name)
                                    .clicked()
                                {
                                    s.desktop_layout = r.id.clone();
                                    apply = true;
                                }
                            }
                        });
                    ui.end_row();
                    ui.label("Gamepad layout (no game)");
                    let text = s
                        .gamepad_layout
                        .clone()
                        .unwrap_or_else(|| "Passthrough".into());
                    egui::ComboBox::from_id_salt("gamepad-layout")
                        .selected_text(text)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(s.gamepad_layout.is_none(), "Passthrough")
                                .clicked()
                            {
                                s.gamepad_layout = None;
                                apply = true;
                            }
                            for r in rows {
                                if ui
                                    .selectable_label(
                                        s.gamepad_layout.as_ref() == Some(&r.id),
                                        &r.name,
                                    )
                                    .clicked()
                                {
                                    s.gamepad_layout = Some(r.id.clone());
                                    apply = true;
                                }
                            }
                        });
                    ui.end_row();
                    ui.label("Steam games");
                    apply |= ui
                        .checkbox(
                            &mut s.steam_game_layouts,
                            "Use Steam's layout: yours, else the game's default",
                        )
                        .on_hover_text("Games assigned on the Games page keep theirs")
                        .changed();
                    ui.end_row();
                    #[cfg(target_os = "linux")]
                    {
                        ui.label("Input backend");
                        ui.horizontal(|ui| {
                            use aurelia_input::settings::InputBackend;
                            apply |= ui
                                .selectable_value(&mut s.input_backend, InputBackend::Sdl, "SDL")
                                .on_hover_text("Default: full haptics and touch sensors")
                                .clicked();
                            apply |= ui
                                .selectable_value(
                                    &mut s.input_backend,
                                    InputBackend::Evdev,
                                    "evdev",
                                )
                                .on_hover_text(
                                    "Reads hid-steam, leaves the controller to other apps; \
                                 no trackpad haptics, needs lizard_mode=N",
                                )
                                .clicked();
                            apply |= ui
                                .selectable_value(
                                    &mut s.input_backend,
                                    InputBackend::Steam,
                                    "Steam",
                                )
                                .on_hover_text(
                                    "Registers like Steam: holds every puck interface and \
                                 shows pads as Steam Virtual Gamepad (28de:11ff). \
                                 Games need `aurelia-input launch`, or SDL ignores the pad",
                                )
                                .clicked();
                            ui.label(
                                RichText::new("applies after a daemon restart")
                                    .small()
                                    .color(egui::Color32::GRAY),
                            );
                        });
                        ui.end_row();
                    }
                    #[cfg(windows)]
                    {
                        use aurelia_input::settings::PadOutput;
                        ui.label("Virtual pad");
                        ui.horizontal(|ui| {
                            apply |= ui
                                .selectable_value(&mut s.pad_output, PadOutput::Vigem, "ViGEmBus")
                                .on_hover_text("Default. Retired upstream, but signed and stable")
                                .clicked();
                            apply |= ui
                                .selectable_value(&mut s.pad_output, PadOutput::Viiper, "VIIPER")
                                .on_hover_text(
                                    "Needs usbip-win2 and viiper.exe beside aurelia-input \
                                     (or AURELIA_VIIPER). Plugging in takes about 2 s",
                                )
                                .clicked();
                            ui.label(
                                RichText::new("switches live")
                                    .small()
                                    .color(egui::Color32::GRAY),
                            );
                        });
                        ui.end_row();
                    }
                    ui.label("Steam button light");
                    ui.horizontal(|ui| {
                        let mut set = s.led_brightness.is_some();
                        if ui
                            .checkbox(&mut set, "")
                            .on_hover_text("Off leaves the controller's own setting")
                            .changed()
                        {
                            s.led_brightness = set.then_some(100);
                            apply = true;
                        }
                        if let Some(b) = s.led_brightness.as_mut() {
                            let r = ui.add(egui::Slider::new(b, 0..=100).suffix(" %"));
                            apply |= r.drag_stopped() || (r.changed() && !r.dragged());
                        }
                    });
                    ui.end_row();
                    ui.label("Mode popup");
                    ui.horizontal(|ui| {
                        apply |= ui.checkbox(&mut s.popup.enabled, "").changed();
                        let r =
                            ui.add(egui::Slider::new(&mut s.popup.ms, 500..=10000).suffix(" ms"));
                        apply |= r.drag_stopped() || (r.changed() && !r.dragged());
                    });
                    ui.end_row();
                });
            ui.add_space(12.0);
            ui.heading("Mode chime");
            egui::Grid::new("chime")
                .num_columns(2)
                .spacing([24.0, 8.0])
                .show(ui, |ui| {
                    let c = &mut s.chime;
                    ui.label("Enabled");
                    apply |= ui.checkbox(&mut c.enabled, "").changed();
                    ui.end_row();
                    apply |= slider(ui, "Desktop pitch", &mut c.desktop_hz, 100..=8000, " Hz");
                    apply |= slider(ui, "Gamepad pitch", &mut c.gamepad_hz, 100..=8000, " Hz");
                    apply |= slider(ui, "Length", &mut c.duration_ms, 10..=1000, " ms");
                    apply |= slider(ui, "Volume", &mut c.gain_db, -40..=0, " dB");
                    apply |= slider(ui, "Wobble rate", &mut c.lfo_hz, 0..=4000, " Hz");
                    apply |= slider(ui, "Wobble depth", &mut c.lfo_depth, 0..=255, "");
                    apply |= slider(ui, "Click", &mut c.click_micros, 0..=65535, " µs");
                });
            ui.horizontal(|ui| {
                if ui.button("▶ Desktop chime").clicked() {
                    let _ = conn.call("haptics.chime", json!({ "mode": "desktop" }));
                }
                if ui.button("▶ Gamepad chime").clicked() {
                    let _ = conn.call("haptics.chime", json!({ "mode": "gamepad" }));
                }
            });
            ui.add_space(12.0);
            if ui.button("Reset all to defaults").clicked() {
                match conn.get::<Settings>("settings.reset", json!({})) {
                    Ok(next) => *s = next,
                    Err(e) => self.message = Some(e),
                }
            }
            if let Some(m) = &self.message {
                ui.label(RichText::new(m).color(egui::Color32::from_rgb(255, 120, 110)));
            }
        });
        if apply {
            let mut patch = serde_json::to_value(&*s).unwrap_or_default();
            // Null clears; absent keeps old.
            for key in ["gamepad_layout", "led_brightness"] {
                if patch.get(key).is_none() {
                    patch[key] = serde_json::Value::Null;
                }
            }
            match conn.get::<Settings>("settings.set", patch) {
                Ok(next) => {
                    *s = next;
                    self.message = None;
                }
                Err(e) => self.message = Some(e),
            }
        }
    }
}
