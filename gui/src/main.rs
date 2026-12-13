//! aurelia-input-gui: controller mapping.

// Release builds: no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod conn;
mod controls;
mod games;
mod gyro;
mod keys;
mod pad;
mod settings;
mod steam;
mod tones;

use egui::{Color32, RichText};
use serde_json::{Value, json};

use conn::Conn;
use controls::Controls;
use games::Games;
use pad::Live;
use settings::SettingsPage;

/// Look shared by all pages.
pub mod theme {
    use egui::Color32;

    /// Aurelia logo gold.
    pub const ACCENT: Color32 = Color32::from_rgb(214, 163, 56);

    pub fn apply(ctx: &egui::Context) {
        ctx.set_theme(egui::Theme::Dark);
        ctx.all_styles_mut(|style| {
            style.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.7);
            style.visuals.selection.stroke.color = Color32::BLACK;
            style.visuals.hyperlink_color = ACCENT;
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            style.spacing.button_padding = egui::vec2(8.0, 4.0);
        });
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Controls,
    Games,
    Settings,
    Tones,
}

struct App {
    conn: Conn,
    page: Page,
    controls: Controls,
    games: Games,
    settings: SettingsPage,
    tones: tones::Tones,
    live: Live,
    status: Value,
    loaded: bool,
    start_error: Option<String>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, page: Page, start_error: Option<String>) -> Self {
        theme::apply(&cc.egui_ctx);
        Self {
            conn: Conn::new(cc.egui_ctx.clone()),
            page,
            controls: Controls::default(),
            games: Games::default(),
            settings: SettingsPage::default(),
            tones: tones::Tones::default(),
            live: Live::default(),
            status: Value::Null,
            loaded: false,
            start_error,
        }
    }

    fn reload(&mut self) {
        self.controls.refresh(&mut self.conn);
        self.fetch_status();
        self.games.refresh(&mut self.conn);
        self.settings.refresh(&mut self.conn);
        if self.controls.listen {
            let _ = self.conn.call("input.capture", json!({ "enabled": true }));
        }
        self.loaded = true;
    }

    fn fetch_status(&mut self) {
        if let Ok(s) = self.conn.call("status", json!({})) {
            self.controls.set_running(&mut self.conn, &s);
            self.status = s;
        }
    }

    fn handle_events(&mut self) {
        for e in self.conn.events() {
            match e["topic"].as_str().unwrap_or_default() {
                "connected" => self.loaded = false,
                "disconnected" => {
                    self.status = Value::Null;
                    self.live = Live::default();
                }
                "input" => {
                    let source = e["source"].as_str().unwrap_or_default().to_string();
                    let input = e["input"].as_str().unwrap_or_default().to_string();
                    let alias = e["alias"].as_str().map(str::to_string);
                    if e["pressed"].as_bool() == Some(true) {
                        if let Some(a) = &alias {
                            self.live.held.insert((source.clone(), a.clone()));
                        }
                        self.live.held.insert((source.clone(), input.clone()));
                        if self.page == Page::Controls {
                            self.controls.on_press(&source, &input);
                        }
                    } else {
                        self.live.held.remove(&(source.clone(), input));
                        if let Some(a) = alias {
                            self.live.held.remove(&(source, a));
                        }
                    }
                }
                "state" => {
                    self.live.attitude.update(&e["pad"]);
                    self.live.pad = Some(e["pad"].clone());
                }
                "settings" => self.settings.set_from_event(&e["settings"]),
                "layouts" => self.controls.refresh(&mut self.conn),
                "mode" | "session" | "controllers" => self.fetch_status(),
                _ => {}
            }
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Aurelia Input")
                    .heading()
                    .color(theme::ACCENT),
            );
            ui.label(RichText::new("controller mapping").color(Color32::GRAY));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.status.is_null() {
                    if ui.button("Start daemon").clicked() {
                        self.start_error = conn::start_daemon().err();
                    }
                    let text = self
                        .conn
                        .error
                        .clone()
                        .unwrap_or_else(|| "connecting…".into());
                    ui.label(RichText::new(text).color(Color32::from_rgb(255, 120, 110)));
                    return;
                }
                let mode = self.status["mode"].as_str().unwrap_or("?").to_string();
                for (id, label) in [("desktop", "Desktop"), ("gamepad", "Gamepad")] {
                    if ui.selectable_label(mode == id, label).clicked() && mode != id {
                        let _ = self.conn.call("mode.set", json!({ "mode": id }));
                    }
                }
                ui.label("Mode");
            });
        });
        if let Some(e) = &self.start_error {
            ui.label(RichText::new(e).color(Color32::from_rgb(255, 120, 110)));
        }
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let controllers = self.status["controllers"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            if controllers.is_empty() {
                ui.label(RichText::new("No controller").color(Color32::GRAY));
            }
            for c in controllers {
                ui.label(format!("🎮 {}", c["name"].as_str().unwrap_or("?")));
            }
            ui.separator();
            let steam = &self.status["steam_layout"];
            let gamepad = match steam["title"].as_str() {
                Some(title) => format!("{title} (Steam)"),
                None => self.status["gamepad_layout"]
                    .as_str()
                    .unwrap_or("—")
                    .to_string(),
            };
            ui.label(format!("Gamepad layout: {gamepad}"));
            ui.label(format!(
                "Desktop layout: {}",
                self.status["desktop_layout"].as_str().unwrap_or("—")
            ));
            if self.status["capture"].as_bool() == Some(true) {
                ui.label(RichText::new("Outputs held while binding").color(theme::ACCENT));
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.handle_events();
        if !self.loaded && self.conn.connected() {
            self.reload();
        }
        egui::Panel::top("header").show(ui, |ui| {
            ui.add_space(4.0);
            self.header(ui);
            ui.add_space(2.0);
        });
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("nav")
            .resizable(false)
            .exact_size(130.0)
            .show(ui, |ui| {
                ui.add_space(8.0);
                for (page, label) in [
                    (Page::Controls, "Controls"),
                    (Page::Games, "Games"),
                    (Page::Settings, "Settings"),
                    (Page::Tones, "Haptic Tuner"),
                ] {
                    let text = RichText::new(label).size(16.0);
                    let button = egui::Button::selectable(self.page == page, text)
                        .min_size(egui::vec2(118.0, 30.0));
                    if ui.add(button).clicked() {
                        if page != self.page && self.controls.listen {
                            self.controls.listen = false;
                            let _ = self.conn.call("input.capture", json!({ "enabled": false }));
                        }
                        self.page = page;
                        if page == Page::Games {
                            self.games.refresh(&mut self.conn);
                        }
                    }
                }
            });
        egui::CentralPanel::default_margins().show(ui, |ui| {
            if self.status.is_null() {
                ui.centered_and_justified(|ui| {
                    ui.label("Waiting for the aurelia-input daemon…");
                });
                return;
            }
            let rows = self.controls.rows.clone();
            match self.page {
                Page::Controls => self.controls.ui(ui, &mut self.conn, &self.live),
                Page::Games => {
                    let session = self.status["session"].clone();
                    self.games.ui(ui, &mut self.conn, &rows, &session);
                }
                Page::Settings => self.settings.ui(ui, &mut self.conn, &rows),
                Page::Tones => self.tones.ui(ui, &mut self.conn),
            }
        });
    }
}

/// Start page from `--page NAME`.
fn start_page() -> Page {
    let args: Vec<String> = std::env::args().collect();
    let name = args
        .iter()
        .position(|a| a == "--page")
        .and_then(|i| args.get(i + 1));
    match name.map(String::as_str) {
        Some("games") => Page::Games,
        Some("settings") => Page::Settings,
        Some("chime" | "haptics") => Page::Tones,
        _ => Page::Controls,
    }
}

fn main() -> eframe::Result {
    #[cfg(any(target_os = "linux", windows))]
    if std::env::args().any(|a| a == conn::DAEMON_FLAG) {
        conn::run_daemon();
    }
    let start_error = conn::refresh_daemon().err();
    let page = start_page();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Aurelia Input")
            .with_app_id("aurelia-input-gui")
            .with_inner_size([1280.0, 1040.0])
            .with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "aurelia-input-gui",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, page, start_error)))),
    )
}
