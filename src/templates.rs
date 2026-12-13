//! Steam's stock controller templates.
//!
//! Offered as presets to import.

#[cfg(not(windows))]
use std::path::Path;
use std::path::PathBuf;

use serde::Serialize;

/// One importable template file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Template {
    pub path: PathBuf,
    /// Controller family, e.g. Xbox.
    pub family: String,
    /// Layout name, e.g. WASD.
    pub label: String,
    /// Suggested layout id.
    pub id: String,
}

const FAMILIES: &[(&str, &str)] = &[
    ("neptune", "Steam Deck"),
    ("xboxone", "Xbox One"),
    ("xbox360", "Xbox 360"),
    ("ps5", "PlayStation 5"),
    ("ps4", "PlayStation 4"),
    ("ps3", "PlayStation 3"),
    ("switch_pro", "Switch Pro"),
    ("switch_joycon_left", "Joy-Con (L)"),
    ("switch_joycon_right", "Joy-Con (R)"),
    ("generic", "Generic"),
    ("android", "Android"),
    ("apple", "Apple"),
    ("mobile_touch", "Touch"),
];

/// Words in names, display form.
fn words(stem: &str) -> String {
    stem.split(['_', '+'])
        .filter(|w| !w.is_empty())
        .map(|w| match w {
            "wasd" => "WASD".to_string(),
            "fps" => "FPS".to_string(),
            w => {
                let mut c = w.chars();
                c.next()
                    .map(|f| f.to_uppercase().chain(c).collect())
                    .unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join(if stem.contains('+') { " + " } else { " " })
}

/// Family, label, id from filename.
pub fn describe(file: &str) -> Option<(String, String, String)> {
    let stem = file.strip_suffix(".vdf")?;
    let Some(rest) = stem.strip_prefix("controller_") else {
        // Unprefixed: Steam Controller.
        let id = format!("steam-{}", stem.replace(['_', '+'], "-"));
        return Some(("Steam Controller".into(), words(stem), id));
    };
    let (key, family) = FAMILIES
        .iter()
        .find(|(k, _)| rest.starts_with(&format!("{k}_")))?;
    let layout = &rest[key.len() + 1..];
    let id = format!("steam-{key}-{layout}").replace(['_', '+'], "-");
    Some((family.to_string(), words(layout), id))
}

/// Steam's template folders that exist.
#[cfg(windows)]
pub fn dirs() -> Vec<PathBuf> {
    crate::platform::steam_dirs()
        .into_iter()
        .map(|d| d.join("controller_base").join("templates"))
        .filter(|d| d.is_dir())
        .collect()
}

/// Steam's template folders that exist.
#[cfg(not(windows))]
pub fn dirs() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME") else {
        return Vec::new();
    };
    let home = Path::new(&home);
    let mut out: Vec<PathBuf> = [
        ".local/share/Steam/controller_base/templates",
        ".steam/steam/controller_base/templates",
    ]
    .iter()
    .map(|d| home.join(d))
    .filter(|d| d.is_dir())
    .filter_map(|d| d.canonicalize().ok())
    .collect();
    out.dedup();
    out
}

/// Every template, family then label.
pub fn list() -> Vec<Template> {
    let mut out = Vec::new();
    for dir in dirs() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some((family, label, id)) = name.to_str().and_then(describe) else {
                continue;
            };
            out.push(Template {
                path: entry.path(),
                family,
                label,
                id,
            });
        }
    }
    out.sort_by(|a, b| (&a.family, &a.label).cmp(&(&b.family, &b.label)));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

#[cfg(test)]
mod tests;
