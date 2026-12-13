//! Settings, layouts and games on disk.
//!
//! Layout: settings.json, games.json, layouts/<id>.json.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

use crate::layout::Layout;
use crate::schema::{Check, check};
use crate::settings::Settings;

/// Layout id meaning no remapping.
pub const PASSTHROUGH: &str = "passthrough";
/// Overrides the store root.
pub const HOME_ENV: &str = "AURELIA_INPUT_HOME";

/// Layouts shipped in the binary.
const BUILTIN: &[(&str, &str)] = &[("desktop", include_str!("../assets/layouts/desktop.json"))];

/// Where a layout comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Shipped, read-only.
    Builtin,
    /// Saved by a user or launcher.
    User,
    /// User file shadows a builtin.
    Override,
}

/// One row of layouts.list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayoutEntry {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub origin: Origin,
}

/// Files under one root folder.
#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

/// Ids: lowercase, digits, . _ -
pub fn valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    let first = chars.next();
    first.is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id.len() <= 64
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c))
}

/// Shipped layout by id.
pub fn builtin(id: &str) -> Option<Layout> {
    BUILTIN
        .iter()
        .find(|(b, _)| *b == id)
        .map(|(_, text)| serde_json::from_str(text).expect("builtin layout parses"))
}

/// Write via temp file and rename.
fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, text)?;
    fs::rename(tmp, path)
}

fn pretty<T: Serialize>(value: &T) -> String {
    let mut text = serde_json::to_string_pretty(value).expect("serializes");
    text.push('\n');
    text
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// $AURELIA_INPUT_HOME or XDG config.
    ///
    /// Windows: %APPDATA%\aurelia-input.
    pub fn default_root() -> PathBuf {
        if let Some(home) = std::env::var_os(HOME_ENV) {
            return home.into();
        }
        #[cfg(windows)]
        if let Some(config) = crate::platform::config_dir() {
            return config.join("aurelia-input");
        }
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        config.join("aurelia-input")
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn settings_path(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    fn games_path(&self) -> PathBuf {
        self.root.join("games.json")
    }

    fn layout_path(&self, id: &str) -> PathBuf {
        self.root.join("layouts").join(format!("{id}.json"))
    }

    /// Defaults when the file is missing.
    pub fn settings(&self) -> Result<Settings, String> {
        Ok(read_json(&self.settings_path())?.unwrap_or_default())
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), String> {
        write_atomic(&self.settings_path(), &pretty(settings)).map_err(|e| e.to_string())
    }

    /// For noticing hand edits.
    pub fn settings_modified(&self) -> Option<SystemTime> {
        fs::metadata(self.settings_path())
            .and_then(|m| m.modified())
            .ok()
    }

    /// Builtins, user layouts, passthrough.
    pub fn layouts(&self) -> Vec<LayoutEntry> {
        let mut out = vec![LayoutEntry {
            id: PASSTHROUGH.into(),
            name: "Passthrough".into(),
            description: "Controller as a plain gamepad.".into(),
            origin: Origin::Builtin,
        }];
        let mut user = Vec::new();
        if let Ok(dir) = fs::read_dir(self.root.join("layouts")) {
            for entry in dir.flatten() {
                let path = entry.path();
                let Some(id) = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .and_then(|n| n.strip_suffix(".json"))
                else {
                    continue;
                };
                if valid_id(id) {
                    user.push(id.to_string());
                }
            }
        }
        user.sort();
        for (id, _) in BUILTIN {
            if !user.iter().any(|u| u == id) {
                let layout = builtin(id).expect("builtin exists");
                out.push(entry(id, &layout, Origin::Builtin));
            }
        }
        for id in user {
            let Ok(layout) = self.layout(&id) else {
                continue;
            };
            let origin = if builtin(&id).is_some() {
                Origin::Override
            } else {
                Origin::User
            };
            out.push(entry(&id, &layout, origin));
        }
        out
    }

    /// Passthrough has no layout.
    pub fn layout(&self, id: &str) -> Result<Layout, String> {
        if !valid_id(id) || id == PASSTHROUGH {
            return Err(format!("no layout {id}"));
        }
        match read_json(&self.layout_path(id))? {
            Some(layout) => Ok(layout),
            None => builtin(id).ok_or_else(|| format!("no layout {id}")),
        }
    }

    pub fn exists(&self, id: &str) -> bool {
        id == PASSTHROUGH || self.layout(id).is_ok()
    }

    /// Saves only layouts that check.
    pub fn put_layout(&self, id: &str, layout: &Layout) -> Result<Check, String> {
        if !valid_id(id) || id == PASSTHROUGH {
            return Err(format!("bad layout id {id:?}"));
        }
        let result = check(layout);
        if !result.is_ok() {
            return Ok(result);
        }
        write_atomic(&self.layout_path(id), &pretty(layout)).map_err(|e| e.to_string())?;
        Ok(result)
    }

    /// True if a user file went.
    pub fn delete_layout(&self, id: &str) -> Result<bool, String> {
        if !valid_id(id) {
            return Err(format!("bad layout id {id:?}"));
        }
        match fs::remove_file(self.layout_path(id)) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Game id to layout id.
    pub fn games(&self) -> Result<BTreeMap<String, String>, String> {
        Ok(read_json(&self.games_path())?.unwrap_or_default())
    }

    /// None clears the game.
    pub fn set_game(&self, game: &str, layout: Option<&str>) -> Result<(), String> {
        if game.trim().is_empty() {
            return Err("empty game id".into());
        }
        let mut games = self.games()?;
        match layout {
            Some(id) if !self.exists(id) => return Err(format!("no layout {id}")),
            Some(id) => {
                games.insert(game.to_string(), id.to_string());
            }
            None => {
                games.remove(game);
            }
        }
        write_atomic(&self.games_path(), &pretty(&games)).map_err(|e| e.to_string())
    }
}

fn entry(id: &str, layout: &Layout, origin: Origin) -> LayoutEntry {
    LayoutEntry {
        id: id.to_string(),
        name: layout.name.clone(),
        description: layout.description.clone(),
        origin,
    }
}

#[cfg(test)]
mod tests;
