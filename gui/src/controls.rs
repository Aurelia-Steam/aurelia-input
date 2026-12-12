//! Controls page: edit one layout.

use aurelia_input::Layout;
use aurelia_input::kind::PadKind;
use aurelia_input::layout::{Action, Bind, Setting, SourceMap, Trigger};
use aurelia_input::output::keys::{KEYS, MOUSE_BUTTONS};
use aurelia_input::schema::{self, Check, ModeInfo, SettingInfo, input_alias};
use egui::{Color32, RichText, Ui};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::conn::Conn;
use crate::keys;
use crate::pad::{self, Live};
use crate::theme;

/// One row of layouts.list.
#[derive(Debug, Clone, Deserialize)]
pub struct LayoutRow {
    pub id: String,
    pub name: String,
    pub origin: String,
}

/// One Steam template.
#[derive(Debug, Clone, Deserialize)]
pub struct PresetRow {
    pub path: String,
    pub family: String,
    pub label: String,
    pub id: String,
}

/// One row of steam.layouts.
#[derive(Debug, Clone, Deserialize)]
pub struct SteamRow {
    pub kind: String,
    pub title: String,
    pub path: String,
    pub app: Option<u32>,
    pub game: Option<String>,
    pub controller: Option<String>,
    pub id: String,
}

impl SteamRow {
    /// Title, game and controller.
    fn label(&self) -> String {
        let mut text = self.title.clone();
        match (&self.game, self.app) {
            (Some(game), _) => text = format!("{game}: {text}"),
            (None, Some(app)) => text = format!("App {app}: {text}"),
            _ => {}
        }
        if let Some(c) = &self.controller {
            let label = aurelia_input::steam_layouts::controller_label(c);
            text = format!("{text}  · {label}");
        }
        text
    }
}

/// Steam layout the daemon applied.
#[derive(Debug, Clone, Deserialize)]
pub struct RunningRow {
    #[serde(flatten)]
    pub row: SteamRow,
    pub reason: String,
}

/// Steam groups, in list order.
const STEAM_KINDS: &[(&str, &str)] = &[
    ("preset", "Steam presets"),
    ("default", "Steam defaults"),
    ("user", "My Steam layouts"),
    ("workshop", "Workshop layouts"),
];

/// A titled binding group.
#[derive(Clone, Copy)]
struct Group {
    title: &'static str,
    source: &'static str,
    /// Switch inputs shown; empty: all.
    only: &'static [&'static str],
}

const LEFT_STICK: Group = Group {
    title: "Left Stick",
    source: "joystick",
    only: &[],
};

const FACE: Group = Group {
    title: "Face Buttons",
    source: "button_diamond",
    only: &[],
};

const RIGHT_STICK: Group = Group {
    title: "Right Stick",
    source: "right_joystick",
    only: &[],
};

const DPAD: Group = Group {
    title: "D-Pad",
    source: "dpad",
    only: &[],
};

const LEFT_PAD: Group = Group {
    title: "Left Trackpad",
    source: "left_trackpad",
    only: &[],
};

const RIGHT_PAD: Group = Group {
    title: "Right Trackpad",
    source: "right_trackpad",
    only: &[],
};

/// Small boxes, row under the controller.
const BOTTOM: &[Group] = &[
    Group {
        title: "Left Trigger",
        source: "left_trigger",
        only: &[],
    },
    Group {
        title: "Left Buttons",
        source: "switch",
        only: &[
            "left_bumper",
            "button_back_left_upper",
            "button_back_left",
            "button_menu",
        ],
    },
    Group {
        title: "Right Trigger",
        source: "right_trigger",
        only: &[],
    },
    Group {
        title: "Right Buttons",
        source: "switch",
        only: &[
            "right_bumper",
            "button_back_right_upper",
            "button_back_right",
            "button_escape",
            "button_capture",
        ],
    },
];

/// Groups per screen area.
struct Panel {
    left: &'static [Group],
    top: &'static [Group],
    right: &'static [Group],
    bottom: &'static [Group],
}

const TRITON: Panel = Panel {
    left: &[LEFT_STICK, LEFT_PAD],
    top: &[DPAD, FACE],
    right: &[RIGHT_STICK, RIGHT_PAD],
    bottom: BOTTOM,
};

const X360: Panel = Panel {
    left: &[LEFT_STICK],
    top: &[DPAD, FACE],
    right: &[RIGHT_STICK],
    bottom: &[
        BOTTOM[0],
        Group {
            title: "Left Buttons",
            source: "switch",
            only: &["left_bumper", "button_menu"],
        },
        BOTTOM[2],
        Group {
            title: "Right Buttons",
            source: "switch",
            only: &["right_bumper", "button_escape"],
        },
    ],
};

const JOYCON_LEFT: Panel = Panel {
    left: &[Group {
        title: "Stick",
        ..LEFT_STICK
    }],
    top: &[FACE],
    right: &[],
    bottom: &[Group {
        title: "Buttons",
        source: "switch",
        only: &[
            "left_bumper",
            "right_bumper",
            "button_back_left_upper",
            "button_back_left",
            "button_escape",
        ],
    }],
};

const JOYCON_RIGHT: Panel = Panel {
    bottom: &[Group {
        title: "Buttons",
        source: "switch",
        only: &[
            "left_bumper",
            "right_bumper",
            "button_back_right_upper",
            "button_back_right",
            "button_escape",
        ],
    }],
    ..JOYCON_LEFT
};

const PAIR: Panel = Panel {
    left: &[LEFT_STICK],
    top: &[
        Group {
            title: "Arrow Buttons",
            ..DPAD
        },
        FACE,
    ],
    right: &[RIGHT_STICK],
    bottom: &[
        Group {
            title: "ZL",
            ..BOTTOM[0]
        },
        Group {
            title: "Left Buttons",
            source: "switch",
            only: &["left_bumper", "button_menu", "button_capture"],
        },
        Group {
            title: "ZR",
            ..BOTTOM[2]
        },
        Group {
            title: "Right Buttons",
            source: "switch",
            only: &["right_bumper", "button_escape"],
        },
    ],
};

fn panel(kind: PadKind) -> &'static Panel {
    match kind {
        PadKind::SteamController => &TRITON,
        PadKind::Xbox360 | PadKind::Other => &X360,
        PadKind::JoyConLeft => &JOYCON_LEFT,
        PadKind::JoyConRight => &JOYCON_RIGHT,
        PadKind::JoyConPair => &PAIR,
    }
}

/// Button names on this controller.
fn kind_label(kind: PadKind, source: &str, input: &str) -> Option<&'static str> {
    use PadKind::*;
    Some(match (kind, source, input) {
        (Xbox360 | Other, "switch", "button_menu") => "Back",
        (Xbox360 | Other, "switch", "button_escape") => "Start",
        (JoyConLeft | JoyConRight, "switch", "left_bumper") => "SL",
        (JoyConLeft | JoyConRight, "switch", "right_bumper") => "SR",
        (JoyConLeft, "switch", "button_back_left_upper") => "L",
        (JoyConLeft, "switch", "button_back_left") => "ZL",
        (JoyConLeft, "switch", "button_escape") => "Minus (−)",
        (JoyConRight, "switch", "button_back_right_upper") => "R",
        (JoyConRight, "switch", "button_back_right") => "ZR",
        (JoyConRight, "switch", "button_escape") => "Plus (+)",
        (JoyConPair, "switch", "left_bumper") => "L",
        (JoyConPair, "switch", "right_bumper") => "R",
        (JoyConPair, "switch", "button_menu") => "Minus (−)",
        (JoyConPair, "switch", "button_escape") => "Plus (+)",
        (JoyConPair, "switch", "button_capture") => "Capture",
        (JoyConPair, "button_diamond", "button_a") => "South (B)",
        (JoyConPair, "button_diamond", "button_b") => "East (A)",
        (JoyConPair, "button_diamond", "button_x") => "West (Y)",
        (JoyConPair, "button_diamond", "button_y") => "North (X)",
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq)]
enum BindTab {
    Gamepad,
    Keyboard,
    Mouse,
}

/// Binding dialog state.
struct BindTarget {
    source: String,
    input: String,
    title: String,
    tab: BindTab,
    search: String,
    add: bool,
    modifiers: Option<egui::Modifiers>,
}

/// New, save-as or import dialog.
struct NameDialog {
    title: &'static str,
    id: String,
    name: String,
    preset: Option<PresetRow>,
    blank: bool,
}

#[derive(Default)]
pub struct Controls {
    pub rows: Vec<LayoutRow>,
    pub presets: Vec<PresetRow>,
    pub steam: Vec<SteamRow>,
    /// Steam layout open, unsaved.
    viewing: Option<SteamRow>,
    /// Applied for the running game.
    running: Option<RunningRow>,
    /// Steam layouts by controller type.
    steam_by_kind: Value,
    /// Controller drawn and edited.
    pub kind: PadKind,
    /// Picked by hand; stop following.
    kind_chosen: bool,
    pub current: Option<String>,
    layout: Layout,
    saved: Layout,
    bind: Option<BindTarget>,
    dialog: Option<NameDialog>,
    pub listen: bool,
    focus: Option<String>,
    message: Option<(bool, String)>,
}

fn mode_of(id: &str) -> Option<&'static ModeInfo> {
    schema::mode(id)
}

fn input_label(source: &str, mode: Option<&ModeInfo>, input: &str) -> &'static str {
    let src = schema::source(source);
    mode.into_iter()
        .flat_map(|m| m.inputs.iter())
        .chain(src.into_iter().flat_map(|s| s.extra_inputs.iter()))
        .find(|n| n.id == input)
        .map_or("?", |n| n.label)
}

/// Short text for a binding list.
pub fn describe(binds: &[Bind]) -> String {
    if binds.is_empty() {
        return "—".into();
    }
    binds
        .iter()
        .map(|b| {
            let what = match &b.action {
                Action::Key(k) => keys::pretty(k),
                Action::Xinput(x) => format!(
                    "Pad {}",
                    schema::XINPUT
                        .iter()
                        .find(|n| n.id.eq_ignore_ascii_case(x))
                        .map_or(x.as_str(), |n| n.label)
                ),
                Action::Mouse(m) => format!("Mouse {}", keys::pretty(m)),
                Action::Wheel(w) if w.eq_ignore_ascii_case("SCROLL_UP") => "Wheel ↑".into(),
                Action::Wheel(_) => "Wheel ↓".into(),
                Action::GameAction { action, .. } => format!("Action {action}"),
                Action::Steam(s) => s.clone(),
            };
            match b.on {
                Trigger::Press => what,
                other => format!("{what} ({other:?})"),
            }
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

impl Controls {
    pub fn dirty(&self) -> bool {
        self.layout != self.saved
    }

    /// Reload list and presets.
    pub fn refresh(&mut self, conn: &mut Conn) {
        if let Ok(rows) = conn.get::<Vec<LayoutRow>>("layouts.list", json!({})) {
            self.rows = rows.into_iter().filter(|r| r.id != "passthrough").collect();
        }
        if let Ok(p) = conn.get("presets.list", json!({})) {
            self.presets = p;
        }
        if let Ok(steam) = conn.get("steam.layouts", json!({})) {
            self.steam = steam;
        }
        if self.viewing.is_some() {
            return;
        }
        let keep = self.current.clone();
        let pick = keep
            .filter(|id| self.rows.iter().any(|r| &r.id == id))
            .or_else(|| self.rows.first().map(|r| r.id.clone()));
        if (pick != self.current || self.saved == Layout::default())
            && let Some(id) = pick
        {
            self.load(conn, &id);
        }
    }

    fn load(&mut self, conn: &mut Conn, id: &str) {
        match conn.get::<Layout>("layouts.get", json!({ "id": id })) {
            Ok(layout) => {
                self.current = Some(id.to_string());
                self.viewing = None;
                self.layout = layout.clone();
                self.saved = layout;
                self.message = None;
            }
            Err(e) => self.message = Some((false, e)),
        }
    }

    fn save(&mut self, conn: &mut Conn, id: &str) {
        let put = json!({ "id": id, "layout": self.layout });
        match conn.call("layouts.put", put) {
            Ok(_) => {
                self.saved = self.layout.clone();
                self.current = Some(id.to_string());
                self.viewing = None;
                self.message = Some((true, format!("Saved {id}")));
                self.refresh(conn);
            }
            Err(e) => self.message = Some((false, e)),
        }
    }

    /// Track controllers and Steam layouts.
    pub fn set_running(&mut self, conn: &mut Conn, status: &Value) {
        if !self.kind_chosen
            && let Some(kind) = status["controllers"]
                .as_array()
                .and_then(|c| c.first())
                .and_then(|c| serde_json::from_value(c["kind"].clone()).ok())
        {
            self.kind = kind;
        }
        self.steam_by_kind = status["steam_layouts"].clone();
        self.follow_running(conn);
    }

    /// Show this type's game layout.
    fn follow_running(&mut self, conn: &mut Conn) {
        let key = serde_json::to_value(self.kind).unwrap_or_default();
        let entry = key
            .as_str()
            .map_or(Value::Null, |k| self.steam_by_kind[k].clone());
        let next: Option<RunningRow> = serde_json::from_value(entry).ok();
        let changed =
            next.as_ref().map(|r| &r.row.path) != self.running.as_ref().map(|r| &r.row.path);
        self.running = next;
        if changed
            && !self.dirty()
            && let Some(r) = self.running.clone()
        {
            self.view_steam(conn, r.row);
        }
    }

    /// Open a Steam layout unsaved.
    fn view_steam(&mut self, conn: &mut Conn, row: SteamRow) {
        let reply = conn
            .call("steam.layout", json!({ "path": row.path }))
            .and_then(|v| {
                let warnings = v["warnings"].as_array().map_or(0, Vec::len);
                serde_json::from_value::<Layout>(v["layout"].clone())
                    .map(|l| (l, warnings))
                    .map_err(|e| e.to_string())
            });
        match reply {
            Ok((mut layout, warnings)) => {
                if layout.name.is_empty() {
                    layout.name = row.title.clone();
                }
                self.layout = layout.clone();
                self.saved = layout;
                self.current = None;
                let note = if warnings > 0 {
                    format!(", {warnings} parts not supported yet")
                } else {
                    String::new()
                };
                self.message = Some((
                    true,
                    format!("Steam layout, not saved: Save as… keeps a copy{note}"),
                ));
                self.viewing = Some(row);
            }
            Err(e) => self.message = Some((false, e)),
        }
    }

    /// A controller press while listening.
    pub fn on_press(&mut self, source: &str, input: &str) {
        if !self.listen || self.bind.is_some() {
            return;
        }
        self.focus = Some(source.to_string());
        let alias = input_alias(source, input);
        let map = self.layout.sources.get(source);
        let mode = map
            .and_then(|m| mode_of(&m.mode))
            .or_else(|| default_mode(source, input));
        let Some(mode) = mode else { return };
        let src = schema::source(source);
        let known = |name: &str| {
            mode.inputs.iter().any(|n| n.id == name)
                || src.is_some_and(|s| s.extra_inputs.iter().any(|n| n.id == name))
        };
        let name = if known(input) {
            input
        } else if let Some(a) = alias.filter(|a| known(a)) {
            a
        } else {
            let title = group_title(self.kind, source, input);
            self.message = Some((
                false,
                format!(
                    "{title} is in {} mode; change its mode to bind {input}",
                    mode.label
                ),
            ));
            return;
        };
        if map.is_none() {
            self.layout.sources.insert(
                source.to_string(),
                SourceMap {
                    mode: mode.id.into(),
                    ..SourceMap::default()
                },
            );
        }
        self.open_bind(source, name, Some(mode));
    }

    fn open_bind(&mut self, source: &str, input: &str, mode: Option<&ModeInfo>) {
        self.bind = Some(BindTarget {
            source: source.into(),
            input: input.into(),
            title: format!(
                "{} › {}",
                group_title(self.kind, source, input),
                kind_label(self.kind, source, input)
                    .unwrap_or_else(|| input_label(source, mode, input))
            ),
            tab: BindTab::Gamepad,
            search: String::new(),
            add: false,
            modifiers: None,
        });
    }

    pub fn ui(&mut self, ui: &mut Ui, conn: &mut Conn, live: &Live) {
        self.toolbar(ui, conn);
        ui.separator();
        let check = schema::check(&self.layout);
        let panel = panel(self.kind);
        egui::ScrollArea::vertical().show(ui, |ui| {
            let gap = ui.spacing().item_spacing.x;
            let side = (ui.available_width() * 0.19).clamp(210.0, 250.0);
            let middle = (ui.available_width() - 2.0 * (side + gap)).max(300.0);
            // Columns flow independently, no gaps.
            ui.horizontal_top(|ui| {
                ui.allocate_ui(egui::vec2(side, 0.0), |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(side);
                        for g in panel.left {
                            self.group(ui, g, live);
                        }
                    });
                });
                ui.allocate_ui(egui::vec2(middle, 0.0), |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(middle);
                        let count = panel.top.len() as f32;
                        let face = (side * 1.3).min((middle - gap) / 2.0);
                        ui.horizontal_top(|ui| {
                            ui.add_space((middle - count * face - (count - 1.0) * gap) / 2.0);
                            for g in panel.top {
                                ui.allocate_ui(egui::vec2(face, 0.0), |ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(face);
                                        self.group(ui, g, live);
                                    });
                                });
                            }
                        });
                        ui.vertical_centered(|ui| {
                            let label = if self.listen {
                                RichText::new("● Listening: press a controller button")
                                    .color(theme::ACCENT)
                            } else {
                                RichText::new("Press to bind from the controller")
                            };
                            if ui
                                .toggle_value(&mut self.listen, label)
                                .on_hover_text("Click a control or press it to edit its binding.")
                                .changed()
                            {
                                let _ =
                                    conn.call("input.capture", json!({ "enabled": self.listen }));
                            }
                            let selected = self.focus.clone();
                            if let Some(ctl) = pad::show(ui, live, selected.as_deref(), self.kind) {
                                self.focus = Some(ctl.source.to_string());
                                if let Some(input) = ctl.input {
                                    let prev = self.listen;
                                    self.listen = true;
                                    self.on_press(ctl.source, input);
                                    self.listen = prev;
                                }
                            }
                            ui.add_space(4.0);
                            check_panel(ui, &check);
                        });
                    });
                });
                ui.allocate_ui(egui::vec2(side, 0.0), |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(side);
                        for g in panel.right {
                            self.group(ui, g, live);
                        }
                    });
                });
            });
            ui.add_space(4.0);
            // Narrow boxes, centred under controller.
            let cell = side.min((ui.available_width() - 3.0 * gap) / 4.0 - 14.0);
            let count = panel.bottom.len() as f32;
            ui.horizontal_top(|ui| {
                ui.add_space(
                    ((ui.available_width() - count * (cell + 14.0) - (count - 1.0) * gap) / 2.0)
                        .max(0.0),
                );
                for g in panel.bottom {
                    ui.allocate_ui(egui::vec2(cell, 0.0), |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(cell);
                            self.group(ui, g, live);
                        });
                    });
                }
            });
        });
        self.bind_dialog(ui.ctx());
        self.name_dialog(ui.ctx(), conn);
    }

    fn toolbar(&mut self, ui: &mut Ui, conn: &mut Conn) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Layout").strong());
            let current = match &self.viewing {
                Some(v) => format!("Steam: {}", v.label()),
                None => self
                    .rows
                    .iter()
                    .find(|r| Some(&r.id) == self.current.as_ref())
                    .map_or("—".to_string(), |r| format!("{}  ({})", r.name, r.id)),
            };
            let mut pick = None;
            let mut steam_pick = None;
            egui::ComboBox::from_id_salt("layout-pick")
                .width(340.0)
                .height(560.0)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .selected_text(current)
                .show_ui(ui, |ui| {
                    if let Some(run) = &self.running {
                        ui.label(RichText::new("Running game").strong());
                        let open = self
                            .viewing
                            .as_ref()
                            .is_some_and(|v| v.path == run.row.path);
                        let text = format!("{}  ({}, in use)", run.row.label(), run.reason);
                        if ui.selectable_label(open, text).clicked() {
                            steam_pick = Some(run.row.clone());
                            ui.close();
                        }
                        ui.separator();
                    }
                    ui.label(RichText::new("My layouts").strong());
                    for r in &self.rows {
                        let text = format!("{}  ({}, {})", r.name, r.id, r.origin);
                        if ui
                            .selectable_label(self.current.as_ref() == Some(&r.id), text)
                            .clicked()
                        {
                            pick = Some(r.id.clone());
                            ui.close();
                        }
                    }
                    ui.separator();
                    for (kind, heading) in STEAM_KINDS {
                        let mut rows: Vec<&SteamRow> =
                            self.steam.iter().filter(|r| r.kind == *kind).collect();
                        rows.sort_by_cached_key(|r| r.label().to_lowercase());
                        if rows.is_empty() {
                            continue;
                        }
                        let title = format!("{heading} ({})", rows.len());
                        ui.menu_button(RichText::new(title).strong(), |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt(("steam-kind", *kind))
                                .max_height(560.0)
                                .show(ui, |ui| {
                                    for r in rows {
                                        let open =
                                            self.viewing.as_ref().is_some_and(|v| v.path == r.path);
                                        if ui.selectable_label(open, r.label()).clicked() {
                                            steam_pick = Some(r.clone());
                                            ui.close();
                                        }
                                    }
                                });
                        });
                    }
                });
            if let Some(id) = pick {
                self.load(conn, &id);
            }
            if let Some(row) = steam_pick {
                self.view_steam(conn, row);
            }
            if ui.button("New").clicked() {
                self.dialog = Some(NameDialog {
                    title: "New layout",
                    id: String::new(),
                    name: String::new(),
                    preset: None,
                    blank: true,
                });
            }
            ui.menu_button("Import preset ▾", |ui| {
                let mut family = String::new();
                egui::ScrollArea::vertical()
                    .max_height(420.0)
                    .show(ui, |ui| {
                        for p in self.presets.clone() {
                            if p.family != family {
                                family = p.family.clone();
                                ui.label(RichText::new(&family).strong());
                            }
                            if ui.button(format!("   {}", p.label)).clicked() {
                                self.dialog = Some(NameDialog {
                                    title: "Import Steam preset",
                                    id: p.id.clone(),
                                    name: format!("{} {}", p.family, p.label),
                                    preset: Some(p),
                                    blank: false,
                                });
                                ui.close();
                            }
                        }
                    });
            });
            ui.separator();
            let id = self.current.clone();
            let dirty = self.dirty();
            let save = egui::Button::new(if dirty { "Save*" } else { "Save" });
            if ui.add_enabled(dirty && id.is_some(), save).clicked()
                && let Some(id) = &id
            {
                self.save(conn, id);
            }
            if ui.button("Save as…").clicked() {
                let id = self
                    .viewing
                    .as_ref()
                    .map_or(String::new(), |v| v.id.clone());
                self.dialog = Some(NameDialog {
                    title: "Save layout as",
                    id,
                    name: self.layout.name.clone(),
                    preset: None,
                    blank: false,
                });
            }
            if ui.add_enabled(dirty, egui::Button::new("Revert")).clicked() {
                self.layout = self.saved.clone();
            }
            let row = self.rows.iter().find(|r| Some(&r.id) == id.as_ref());
            let deletable = row.is_some_and(|r| r.origin != "builtin");
            let delete_text = if row.is_some_and(|r| r.origin == "override") {
                "Reset to built-in"
            } else {
                "Delete"
            };
            if ui
                .add_enabled(deletable, egui::Button::new(delete_text))
                .clicked()
                && let Some(id) = &id
            {
                match conn.call("layouts.delete", json!({ "id": id })) {
                    Ok(_) => {
                        self.saved = Layout::default();
                        self.refresh(conn);
                    }
                    Err(e) => self.message = Some((false, e)),
                }
            }
            ui.separator();
            ui.menu_button("Use for ▾", |ui| {
                if let Some(id) = &id {
                    if ui.button("Desktop mode").clicked() {
                        let r = conn.call("settings.set", json!({ "desktop_layout": id }));
                        self.message = Some(result_text(r, "desktop layout set"));
                        ui.close();
                    }
                    if ui.button("Gamepad mode (no game running)").clicked() {
                        let r = conn.call("settings.set", json!({ "gamepad_layout": id }));
                        self.message = Some(result_text(r, "default gamepad layout set"));
                        ui.close();
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Gamepad").strong());
            let before = self.kind;
            egui::ComboBox::from_id_salt("gamepad-kind")
                .width(180.0)
                .selected_text(self.kind.label())
                .show_ui(ui, |ui| {
                    for kind in PadKind::ALL {
                        ui.selectable_value(&mut self.kind, kind, kind.label());
                    }
                });
            if self.kind != before {
                self.kind_chosen = true;
                self.focus = None;
                self.follow_running(conn);
            }
            ui.add_space(12.0);
            ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut self.layout.name).desired_width(240.0));
            if let Some((ok, text)) = &self.message {
                let color = if *ok {
                    Color32::LIGHT_GREEN
                } else {
                    Color32::from_rgb(255, 120, 110)
                };
                ui.label(RichText::new(text).color(color));
            }
        });
    }

    fn group(&mut self, ui: &mut Ui, g: &Group, live: &Live) {
        let Some(src) = schema::source(g.source) else {
            return;
        };
        let focused = self.focus.as_deref() == Some(g.source);
        let active = live.is_held(g.source, None)
            && (g.only.is_empty() || g.only.iter().any(|i| live.is_held(g.source, Some(i))));
        let stroke = if active {
            egui::Stroke::new(1.5, pad::ACTIVE)
        } else if focused {
            egui::Stroke::new(1.5, theme::ACCENT)
        } else {
            ui.visuals().widgets.noninteractive.bg_stroke
        };
        ui.vertical_centered(|ui| ui.label(RichText::new(g.title).strong()));
        egui::Frame::group(ui.style())
            .stroke(stroke)
            .inner_margin(6.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if g.only.is_empty() {
                    self.mode_combo(ui, g.source, src.modes);
                }
                let Some(map) = self.layout.sources.get(g.source) else {
                    if !g.only.is_empty() {
                        self.input_grid(ui, g.source, g.only, None, live);
                    } else {
                        ui.label(RichText::new("Off").color(Color32::GRAY));
                    }
                    return;
                };
                let mode = mode_of(&map.mode);
                let inputs: Vec<&'static str> = if g.only.is_empty() {
                    mode.into_iter()
                        .flat_map(|m| m.inputs.iter())
                        .chain(src.extra_inputs.iter())
                        .map(|n| n.id)
                        .collect()
                } else {
                    g.only.to_vec()
                };
                self.input_grid(ui, g.source, &inputs, mode, live);
                if g.only.is_empty()
                    && let Some(mode) = mode
                {
                    self.settings_rows(ui, g.source, mode);
                }
            });
        ui.add_space(4.0);
    }

    fn mode_combo(&mut self, ui: &mut Ui, source: &str, modes: &[&'static str]) {
        let current = self.layout.sources.get(source).map(|m| m.mode.clone());
        let label = current
            .as_deref()
            .and_then(mode_of)
            .map_or("Off", |m| m.label);
        let mut pick: Option<Option<&str>> = None;
        egui::ComboBox::from_id_salt(("mode", source))
            .width(ui.available_width() - 8.0)
            .selected_text(label)
            .show_ui(ui, |ui| {
                if ui.selectable_label(current.is_none(), "Off").clicked() {
                    pick = Some(None);
                }
                for m in modes.iter().filter_map(|m| mode_of(m)) {
                    if ui
                        .selectable_label(current.as_deref() == Some(m.id), m.label)
                        .clicked()
                    {
                        pick = Some(Some(m.id));
                    }
                }
            });
        match pick {
            Some(None) => {
                self.layout.sources.remove(source);
            }
            Some(Some(mode)) => self.set_mode(source, mode),
            None => {}
        }
    }

    /// Change mode, keep matching bindings.
    fn set_mode(&mut self, source: &str, mode: &str) {
        let Some(info) = mode_of(mode) else { return };
        let src = schema::source(source);
        let map = self.layout.sources.entry(source.to_string()).or_default();
        map.mode = mode.to_string();
        let valid = |name: &str| {
            info.inputs.iter().any(|n| n.id == name)
                || src.is_some_and(|s| s.extra_inputs.iter().any(|n| n.id == name))
        };
        let old = std::mem::take(&mut map.inputs);
        for (input, binds) in old {
            let name = if valid(&input) {
                Some(input.clone())
            } else {
                input_alias(source, &input)
                    .filter(|a| valid(a))
                    .map(str::to_string)
            };
            if let Some(name) = name {
                map.inputs.insert(name, binds);
            }
        }
        map.settings
            .retain(|k, _| info.settings.iter().any(|s| s.id == k));
    }

    /// Two cells per row, Eden style.
    fn input_grid(
        &mut self,
        ui: &mut Ui,
        source: &str,
        inputs: &[&'static str],
        mode: Option<&ModeInfo>,
        live: &Live,
    ) {
        for pair in inputs.chunks(2) {
            ui.columns(2, |cols| {
                for (col, input) in cols.iter_mut().zip(pair) {
                    self.input_cell(col, source, input, mode, live);
                }
            });
        }
    }

    fn input_cell(
        &mut self,
        ui: &mut Ui,
        source: &str,
        input: &str,
        mode: Option<&ModeInfo>,
        live: &Live,
    ) {
        let binds = self
            .layout
            .sources
            .get(source)
            .and_then(|m| m.inputs.get(input))
            .cloned()
            .unwrap_or_default();
        let held = live.is_held(source, Some(input))
            || input_alias(source, input).is_some_and(|a| live.is_held(source, Some(a)));
        ui.vertical_centered(|ui| {
            let name = kind_label(self.kind, source, input)
                .unwrap_or_else(|| input_label(source, mode, input));
            let label = RichText::new(name).size(12.0);
            let label = if held {
                label.color(pad::ACTIVE).strong()
            } else {
                label
            };
            ui.add(egui::Label::new(label).truncate());
            let text = describe(&binds);
            let button = egui::Button::new(text)
                .truncate()
                .min_size(egui::vec2(ui.available_width(), 22.0));
            let resp = ui
                .add(button)
                .on_hover_text("Click to bind, right-click to clear");
            if resp.clicked() {
                if !self.layout.sources.contains_key(source) {
                    self.layout.sources.insert(
                        source.to_string(),
                        SourceMap {
                            mode: "switches".into(),
                            ..SourceMap::default()
                        },
                    );
                }
                self.open_bind(source, input, mode);
            }
            if resp.secondary_clicked()
                && let Some(map) = self.layout.sources.get_mut(source)
            {
                map.inputs.remove(input);
            }
        });
    }

    /// Two settings per row.
    fn settings_rows(&mut self, ui: &mut Ui, source: &str, mode: &ModeInfo) {
        let Some(map) = self.layout.sources.get_mut(source) else {
            return;
        };
        let shown: Vec<&SettingInfo> = mode
            .settings
            .iter()
            .filter(|s| s.applies_to(source))
            .collect();
        for pair in shown.chunks(2) {
            ui.columns(2, |cols| {
                for (ui, &s) in cols.iter_mut().zip(pair) {
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(s.label).size(11.0).color(Color32::GRAY));
                        setting_cell(ui, map, source, s);
                    });
                }
            });
        }
    }

    fn bind_dialog(&mut self, ctx: &egui::Context) {
        let Some(target) = self.bind.as_mut() else {
            return;
        };
        let mut chosen: Option<Action> = None;
        let mut close = false;
        let mut clear = false;
        let binds = self
            .layout
            .sources
            .get(&target.source)
            .and_then(|m| m.inputs.get(&target.input))
            .cloned()
            .unwrap_or_default();
        let mut remove: Option<usize> = None;
        let mut retrigger: Option<(usize, Trigger)> = None;
        egui::Modal::new(egui::Id::unique("bind-dialog")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.heading(&target.title);
            ui.add_space(4.0);
            if binds.is_empty() {
                ui.label(RichText::new("Not bound").color(Color32::GRAY));
            }
            for (i, b) in binds.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(describe(std::slice::from_ref(&Bind {
                            on: Trigger::Press,
                            ..b.clone()
                        })))
                        .monospace(),
                    );
                    egui::ComboBox::from_id_salt(("trigger", i))
                        .selected_text(format!("{:?}", b.on))
                        .show_ui(ui, |ui| {
                            for t in schema::TRIGGERS {
                                let text = if t.supported {
                                    t.label.to_string()
                                } else {
                                    format!("{} (not yet)", t.label)
                                };
                                if ui.selectable_label(b.on == t.id, text).clicked() {
                                    retrigger = Some((i, t.id));
                                }
                            }
                        });
                    if ui.small_button("✕").clicked() {
                        remove = Some(i);
                    }
                });
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.selectable_value(&mut target.tab, BindTab::Gamepad, "Gamepad");
                ui.selectable_value(&mut target.tab, BindTab::Keyboard, "Keyboard");
                ui.selectable_value(&mut target.tab, BindTab::Mouse, "Mouse");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.checkbox(&mut target.add, "Add, don't replace");
                });
            });
            ui.add_space(6.0);
            match target.tab {
                BindTab::Gamepad => {
                    egui::Grid::new("xinput-grid")
                        .num_columns(4)
                        .show(ui, |ui| {
                            for (i, n) in schema::XINPUT.iter().enumerate() {
                                if ui
                                    .add_sized([104.0, 26.0], egui::Button::new(n.label))
                                    .clicked()
                                {
                                    chosen = Some(Action::Xinput(n.id.into()));
                                }
                                if i % 4 == 3 {
                                    ui.end_row();
                                }
                            }
                        });
                }
                BindTab::Keyboard => {
                    ui.label(RichText::new("Press a key now, or pick one:").color(theme::ACCENT));
                    let (events, mods) = ui.input(|i| (i.events.clone(), i.modifiers));
                    for e in &events {
                        if let egui::Event::Key {
                            key,
                            pressed: true,
                            repeat: false,
                            ..
                        } = e
                            && let Some(name) = keys::steam_key(*key)
                        {
                            chosen = Some(Action::Key(name.into()));
                        }
                    }
                    if let Some(before) = target.modifiers
                        && let Some(name) = keys::new_modifier(before, mods)
                    {
                        chosen = Some(Action::Key(name.into()));
                    }
                    target.modifiers = Some(mods);
                    ui.add(egui::TextEdit::singleline(&mut target.search).hint_text("Search keys"));
                    egui::ScrollArea::vertical()
                        .max_height(220.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let q = target.search.to_uppercase();
                                for (name, _) in KEYS.iter().filter(|(n, _)| n.contains(&q)) {
                                    if ui.button(keys::pretty(name)).on_hover_text(*name).clicked()
                                    {
                                        chosen = Some(Action::Key((*name).into()));
                                    }
                                }
                            });
                        });
                }
                BindTab::Mouse => {
                    ui.horizontal_wrapped(|ui| {
                        for (name, _) in MOUSE_BUTTONS {
                            if ui.button(format!("Mouse {}", keys::pretty(name))).clicked() {
                                chosen = Some(Action::Mouse(name.into()));
                            }
                        }
                        if ui.button("Wheel ↑").clicked() {
                            chosen = Some(Action::Wheel("SCROLL_UP".into()));
                        }
                        if ui.button("Wheel ↓").clicked() {
                            chosen = Some(Action::Wheel("SCROLL_DOWN".into()));
                        }
                    });
                }
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Clear").clicked() {
                    clear = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Done").clicked() {
                        close = true;
                    }
                });
            });
        });
        let source = target.source.clone();
        let input = target.input.clone();
        let add = target.add;
        let map = self.layout.sources.entry(source).or_default();
        let list = map.inputs.entry(input.clone()).or_default();
        if clear {
            list.clear();
        }
        if let Some(i) = remove {
            list.remove(i);
        }
        if let Some((i, t)) = retrigger
            && let Some(b) = list.get_mut(i)
        {
            b.on = t;
        }
        if let Some(action) = chosen {
            if !add {
                list.clear();
            }
            list.push(Bind::press(action));
            if !add {
                close = true;
            }
        }
        if list.is_empty() {
            map.inputs.remove(&input);
        }
        if close {
            self.bind = None;
        }
    }

    fn name_dialog(&mut self, ctx: &egui::Context, conn: &mut Conn) {
        let Some(d) = self.dialog.as_mut() else {
            return;
        };
        let mut ok = false;
        let mut cancel = false;
        egui::Modal::new(egui::Id::unique("name-dialog")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading(d.title);
            egui::Grid::new("name-grid").num_columns(2).show(ui, |ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut d.name);
                ui.end_row();
                ui.label("Id");
                ui.text_edit_singleline(&mut d.id);
                ui.end_row();
            });
            let valid = aurelia_input::store::valid_id(&d.id);
            if !valid {
                ui.label(
                    RichText::new("Id: lowercase letters, digits, . _ -")
                        .small()
                        .color(Color32::GRAY),
                );
            }
            if let Some(p) = &d.preset {
                ui.label(RichText::new(&p.path).small().color(Color32::GRAY));
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(valid && !d.name.trim().is_empty(), egui::Button::new("OK"))
                    .clicked()
                {
                    ok = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
        if cancel {
            self.dialog = None;
        }
        if !ok {
            return;
        }
        let d = self.dialog.take().expect("dialog open");
        if let Some(p) = d.preset {
            let params = json!({ "id": d.id, "path": p.path, "name": d.name });
            match conn.call("layouts.import_steam", params) {
                Ok(v) => {
                    let warnings = v["warnings"].as_array().map_or(0, Vec::len)
                        + v["check"]["warnings"].as_array().map_or(0, Vec::len);
                    self.refresh(conn);
                    self.load(conn, &d.id);
                    self.message = Some((
                        true,
                        format!("Imported {} ({warnings} parts not supported yet)", d.name),
                    ));
                }
                Err(e) => self.message = Some((false, e)),
            }
            return;
        }
        if d.blank {
            self.layout = Layout {
                name: d.name,
                ..Layout::default()
            };
        } else {
            self.layout.name = d.name;
        }
        self.save(conn, &d.id);
        self.load(conn, &d.id);
    }
}

/// Default mode for new sources.
fn default_mode(source: &str, input: &str) -> Option<&'static ModeInfo> {
    let src = schema::source(source)?;
    let alias = input_alias(source, input);
    src.modes.iter().filter_map(|m| mode_of(m)).find(|m| {
        m.inputs
            .iter()
            .any(|n| n.id == input || Some(n.id) == alias)
            || src.extra_inputs.iter().any(|n| n.id == input)
    })
}

/// One compact setting widget.
fn setting_cell(ui: &mut Ui, map: &mut SourceMap, source: &str, s: &SettingInfo) {
    ui.horizontal(|ui| {
        let set = map.settings.get(s.id).and_then(|v| match v {
            Setting::Number(n) => Some(*n),
            Setting::Text(_) => None,
        });
        let mut value = set.or(s.default).unwrap_or(s.min);
        let reset = if set.is_some() { 22.0 } else { 0.0 };
        let width = ui.available_width() - reset;
        let changed = if s.choices.is_empty() {
            let speed = ((s.max - s.min) / 200.0).max(0.01);
            ui.add_sized(
                [width, 20.0],
                egui::DragValue::new(&mut value)
                    .range(s.min..=s.max)
                    .speed(speed),
            )
            .changed()
        } else {
            let text = match set {
                None if s.default.is_none() => "Same side".to_string(),
                _ => s
                    .choices
                    .iter()
                    .find(|(v, _)| *v == value)
                    .map_or(value.to_string(), |(_, l)| l.to_string()),
            };
            let mut changed = false;
            egui::ComboBox::from_id_salt((source, s.id))
                .width(width - 8.0)
                .selected_text(text)
                .show_ui(ui, |ui| {
                    for (v, l) in s.choices {
                        if ui.selectable_label(set == Some(*v), *l).clicked() {
                            value = *v;
                            changed = true;
                        }
                    }
                });
            changed
        };
        if changed {
            map.settings
                .insert(s.id.to_string(), Setting::Number(value));
        }
        if set.is_some() && ui.small_button("↺").on_hover_text("Default").clicked() {
            map.settings.remove(s.id);
        }
    });
}

fn group_title(kind: PadKind, source: &str, input: &str) -> &'static str {
    let p = panel(kind);
    [p.left, p.top, p.right, p.bottom]
        .into_iter()
        .flatten()
        .find(|g| g.source == source && (g.only.is_empty() || g.only.contains(&input)))
        .map_or("Control", |g| g.title)
}

fn result_text(r: Result<serde_json::Value, String>, ok: &str) -> (bool, String) {
    match r {
        Ok(_) => (true, ok.to_string()),
        Err(e) => (false, e),
    }
}

fn check_panel(ui: &mut Ui, check: &Check) {
    for e in &check.errors {
        ui.label(RichText::new(format!("✖ {e}")).color(Color32::from_rgb(255, 120, 110)));
    }
    if !check.warnings.is_empty() {
        egui::CollapsingHeader::new(
            RichText::new(format!("{} parts not active yet", check.warnings.len()))
                .color(Color32::from_rgb(230, 190, 90)),
        )
        .id_salt("warnings")
        .show(ui, |ui| {
            for w in &check.warnings {
                ui.label(RichText::new(w).small());
            }
        });
    }
}
