//! Games page: assign layouts to games.

use std::collections::{BTreeMap, HashMap};

use egui::{Color32, RichText, Ui};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::conn::Conn;
use crate::controls::LayoutRow;
use crate::steam;
use crate::theme;

/// One row of processes.list.
#[derive(Debug, Clone, Deserialize)]
pub struct ProcessRow {
    pub pid: u32,
    pub name: String,
    pub command: String,
    pub steam_app: Option<u32>,
    pub game: String,
}

#[derive(Default)]
pub struct Games {
    games: BTreeMap<String, String>,
    processes: Vec<ProcessRow>,
    filter: String,
    show_all: bool,
    /// Layout picked for new games.
    layout: String,
    manual: String,
    names: HashMap<u32, String>,
    message: Option<(bool, String)>,
}

fn layout_combo(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    rows: &[LayoutRow],
    value: &mut String,
) -> bool {
    let mut changed = false;
    let text = if value == "passthrough" {
        "Passthrough".to_string()
    } else {
        rows.iter()
            .find(|r| &r.id == value)
            .map_or(value.clone(), |r| r.name.clone())
    };
    egui::ComboBox::from_id_salt(id)
        .width(200.0)
        .selected_text(text)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(value == "passthrough", "Passthrough")
                .clicked()
            {
                *value = "passthrough".into();
                changed = true;
            }
            for r in rows {
                if ui.selectable_label(*value == r.id, &r.name).clicked() {
                    *value = r.id.clone();
                    changed = true;
                }
            }
        });
    changed
}

impl Games {
    pub fn refresh(&mut self, conn: &mut Conn) {
        if let Ok(g) = conn.get("games.list", json!({})) {
            self.games = g;
        }
        self.refresh_processes(conn);
        if self.names.is_empty() {
            self.names = steam::app_names();
        }
    }

    fn refresh_processes(&mut self, conn: &mut Conn) {
        if let Ok(p) = conn.get("processes.list", json!({ "all": self.show_all })) {
            self.processes = p;
        }
    }

    fn assign(&mut self, conn: &mut Conn, game: &str, layout: Option<&str>) {
        match conn.call("games.set", json!({ "game": game, "layout": layout })) {
            Ok(_) => {
                let label = steam::game_label(game, &self.names);
                self.message = Some(match layout {
                    Some(l) => (true, format!("{label} → {l}")),
                    None => (true, format!("{label} removed")),
                });
                if let Ok(g) = conn.get("games.list", json!({})) {
                    self.games = g;
                }
            }
            Err(e) => self.message = Some((false, e)),
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, conn: &mut Conn, rows: &[LayoutRow], session: &Value) {
        if self.layout.is_empty() {
            self.layout = rows.first().map_or("passthrough".into(), |r| r.id.clone());
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Now playing");
            if session.is_null() {
                ui.label(RichText::new("No game session.").color(Color32::GRAY));
            } else {
                ui.horizontal(|ui| {
                    let game = session["game"].as_str().unwrap_or("(no id)");
                    ui.label(RichText::new(steam::game_label(game, &self.names)).strong().color(theme::ACCENT));
                    ui.label(format!(
                        "layout {}, pid {}{}",
                        session["layout"].as_str().unwrap_or("?"),
                        session["pid"],
                        if session["detected"].as_bool() == Some(true) { ", detected" } else { "" }
                    ));
                    if ui.button("Stop").clicked() {
                        let _ = conn.call("session.stop", json!({}));
                    }
                });
            }
            ui.add_space(12.0);
            ui.heading("Your games");
            if let Some((ok, text)) = &self.message {
                let color = if *ok { Color32::LIGHT_GREEN } else { Color32::from_rgb(255, 120, 110) };
                ui.label(RichText::new(text).color(color));
            }
            if self.games.is_empty() {
                ui.label(RichText::new("No games yet. Pick a running game below.").color(Color32::GRAY));
            }
            let mut changes: Vec<(String, Option<String>)> = Vec::new();
            egui::Grid::new("games-grid").striped(true).num_columns(3).show(ui, |ui| {
                for (game, layout) in &self.games {
                    ui.label(steam::game_label(game, &self.names));
                    let mut value = layout.clone();
                    if layout_combo(ui, ("game", game), rows, &mut value) {
                        changes.push((game.clone(), Some(value)));
                    }
                    if ui.button("Remove").clicked() {
                        changes.push((game.clone(), None));
                    }
                    ui.end_row();
                }
            });
            for (game, layout) in changes {
                self.assign(conn, &game, layout.as_deref());
            }

            ui.add_space(12.0);
            ui.heading("Add a running game");
            ui.horizontal(|ui| {
                ui.label("Layout");
                let mut layout = self.layout.clone();
                layout_combo(ui, "new-game-layout", rows, &mut layout);
                self.layout = layout;
                ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter").desired_width(160.0));
                if ui.checkbox(&mut self.show_all, "All processes").changed() || ui.button("Refresh").clicked() {
                    self.refresh_processes(conn);
                }
            });
            let filter = self.filter.to_lowercase();
            let mut assign: Option<String> = None;
            egui::Grid::new("proc-grid").striped(true).num_columns(4).show(ui, |ui| {
                ui.label(RichText::new("Process").strong());
                ui.label(RichText::new("Game").strong());
                ui.label(RichText::new("PID").strong());
                ui.end_row();
                for p in self.processes.iter().filter(|p| {
                    filter.is_empty()
                        || p.name.to_lowercase().contains(&filter)
                        || p.command.to_lowercase().contains(&filter)
                }) {
                    ui.label(&p.name).on_hover_text(&p.command);
                    let label = match p.steam_app {
                        Some(_) => steam::game_label(&p.game, &self.names),
                        None => p.game.clone(),
                    };
                    ui.label(label);
                    ui.label(p.pid.to_string());
                    let known = self.games.contains_key(&p.game);
                    if ui.add_enabled(!known, egui::Button::new(if known { "Added" } else { "Assign" })).clicked() {
                        assign = Some(p.game.clone());
                    }
                    ui.end_row();
                }
            });
            if let Some(game) = assign {
                let layout = self.layout.clone();
                self.assign(conn, &game, Some(&layout));
            }

            ui.add_space(12.0);
            ui.heading("Add by id");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.manual)
                        .hint_text("steam:2694490 or exe:game.exe")
                        .desired_width(240.0),
                );
                let ok = self.manual.starts_with("steam:") || self.manual.starts_with("exe:") || self.manual.contains(':');
                if ui.add_enabled(ok, egui::Button::new("Add")).clicked() {
                    let game = self.manual.trim().to_lowercase();
                    let layout = self.layout.clone();
                    self.assign(conn, &game, Some(&layout));
                    self.manual.clear();
                }
            });
            ui.add_space(12.0);
            ui.label(RichText::new("Assigned Steam and executable games switch layouts by themselves while they run.").color(Color32::GRAY));
            ui.horizontal(|ui| {
                ui.label(RichText::new("Steam launch options:").color(Color32::GRAY));
                ui.code("aurelia-input launch -- %command%");
            });
        });
    }
}
