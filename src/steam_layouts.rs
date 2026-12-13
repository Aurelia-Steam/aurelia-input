//! Layouts Steam keeps on disk.
//!
//! Presets, built-in defaults, the user's
//! own saves and workshop downloads.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::configset::{ConfigSet, Selection};
use crate::kind::PadKind;

/// Where a Steam layout comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// controller_base/templates.
    Preset,
    /// controller_base, desktop and chords.
    Default,
    /// User's saves per game.
    User,
    /// Downloaded workshop configs.
    Workshop,
}

/// One Steam layout file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SteamLayout {
    pub kind: Kind,
    pub title: String,
    pub path: PathBuf,
    /// Game it belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app: Option<u32>,
    /// Game name, when installed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game: Option<String>,
    /// e.g. controller_triton.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub controller: Option<String>,
    /// Suggested id when saved.
    pub id: String,
}

/// Bytes read for titles.
const HEAD: usize = 8192;
/// Steam Controller workshop app.
const CONFIGS_APP: &str = "241100";

/// Steam install roots that exist.
#[cfg(windows)]
pub fn roots() -> Vec<PathBuf> {
    crate::platform::steam_dirs()
}

/// Steam install roots that exist.
#[cfg(not(windows))]
pub fn roots() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME") else {
        return Vec::new();
    };
    let home = Path::new(&home);
    let mut out: Vec<PathBuf> = [".local/share/Steam", ".steam/steam"]
        .iter()
        .map(|d| home.join(d))
        .filter(|d| d.is_dir())
        .filter_map(|d| d.canonicalize().ok())
        .collect();
    out.dedup();
    out
}

/// Inside a Steam root?
pub fn is_steam_file(path: &Path) -> bool {
    #[cfg(windows)]
    let path = crate::platform::canonical(path);
    #[cfg(not(windows))]
    let path = path.canonicalize().ok();
    let Some(path) = path else {
        return false;
    };
    roots().iter().any(|r| path.starts_with(r))
}

/// Everything, grouped by kind.
pub fn list() -> Vec<SteamLayout> {
    let mut out: Vec<SteamLayout> = crate::templates::list()
        .into_iter()
        .map(|t| SteamLayout {
            kind: Kind::Preset,
            title: format!("{} {}", t.family, t.label),
            path: t.path,
            app: None,
            game: None,
            controller: None,
            id: t.id,
        })
        .collect();
    for root in roots() {
        let names = game_names(&root);
        out.extend(defaults(&root));
        out.extend(user_saves(&root, &names));
        out.extend(workshop(&root, &names));
    }
    out.sort_by(|a, b| (a.kind, &a.game, &a.title).cmp(&(b.kind, &b.game, &b.title)));
    out.dedup_by(|a, b| a.path == b.path);
    out.retain(|l| has_presets(&l.path));
    out
}

/// Only configs that open as layouts.
fn has_presets(path: &Path) -> bool {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| crate::ControllerConfig::parse(&t).ok())
        .is_some_and(|c| !c.presets.is_empty())
}

/// controller_triton to Steam Controller.
pub fn controller_label(kind: &str) -> String {
    let key = kind.strip_prefix("controller_").unwrap_or(kind);
    let known = [
        ("triton", "Steam Controller"),
        ("steamcontroller_gordon", "Steam Controller (2015)"),
        ("neptune", "Steam Deck"),
        ("xboxone", "Xbox One"),
        ("xbox360", "Xbox 360"),
        ("xboxelite", "Xbox Elite"),
        ("ps5", "PlayStation 5"),
        ("ps4", "PlayStation 4"),
        ("ps3", "PlayStation 3"),
        ("switch_pro", "Switch Pro"),
        ("generic", "Generic"),
        ("mobile_touch", "Touch"),
    ];
    known
        .iter()
        .find(|(k, _)| *k == key)
        .map_or_else(|| words(key), |(_, label)| (*label).to_string())
}

/// Steam's built-in configs.
fn defaults(root: &Path) -> Vec<SteamLayout> {
    files(&root.join("controller_base"))
        .into_iter()
        .filter_map(|path| {
            let head = mapping_head(&path)?;
            let stem = path.file_stem()?.to_str()?.to_string();
            Some(SteamLayout {
                kind: Kind::Default,
                title: title(&head).unwrap_or_else(|| words(&stem)),
                controller: field(&head, "controller_type"),
                app: None,
                game: None,
                id: slug(&format!("steam-default-{stem}")),
                path,
            })
        })
        .collect()
}

/// Steam Controller Configs/<account>/config/<app>/.
fn user_saves(root: &Path, names: &HashMap<u32, String>) -> Vec<SteamLayout> {
    let mut out = Vec::new();
    for config in account_configs(root) {
        for dir in subdirs(&config) {
            let Some(app) = dir.file_name().and_then(|n| n.to_str()?.parse().ok()) else {
                continue;
            };
            for path in files(&dir) {
                let Some(head) = mapping_head(&path) else {
                    continue;
                };
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                let controller = field(&head, "controller_type");
                let fallback = || match &controller {
                    Some(c) => format!("My layout ({})", controller_label(c)),
                    None => words(stem),
                };
                out.push(SteamLayout {
                    kind: Kind::User,
                    title: title(&head).unwrap_or_else(fallback),
                    controller,
                    game: names.get(&app).cloned(),
                    app: Some(app),
                    id: slug(&format!("steam-{app}-{stem}")),
                    path,
                });
            }
        }
    }
    out
}

/// workshop/content/241100/<file id>/.
fn workshop(root: &Path, names: &HashMap<u32, String>) -> Vec<SteamLayout> {
    let apps = workshop_apps(root);
    let base = root.join("steamapps/workshop/content").join(CONFIGS_APP);
    let mut out = Vec::new();
    for dir in subdirs(&base) {
        let Some(file_id) = dir
            .file_name()
            .and_then(|n| n.to_str()?.parse::<u64>().ok())
        else {
            continue;
        };
        for path in files(&dir) {
            let Some(head) = mapping_head(&path) else {
                continue;
            };
            let app = apps.get(&file_id).copied();
            out.push(SteamLayout {
                kind: Kind::Workshop,
                title: title(&head).unwrap_or_else(|| format!("Workshop {file_id}")),
                controller: field(&head, "controller_type"),
                game: app.and_then(|a| names.get(&a).cloned()),
                app,
                id: format!("steam-workshop-{file_id}"),
                path,
            });
        }
    }
    out
}

/// Workshop id to app, from configsets.
fn workshop_apps(root: &Path) -> HashMap<u64, u32> {
    let mut out = HashMap::new();
    for config in account_configs(root) {
        for path in files(&config) {
            let is_set = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("configset_"));
            let Some(set) = is_set
                .then(|| std::fs::read_to_string(&path).ok())
                .flatten()
                .and_then(|t| ConfigSet::parse(&t).ok())
            else {
                continue;
            };
            for (app, choice) in set.entries {
                if let (Selection::Workshop(id), Ok(app)) = (choice, app.parse()) {
                    out.insert(id, app);
                }
            }
        }
    }
    out
}

/// Each account's config folder.
fn account_configs(root: &Path) -> Vec<PathBuf> {
    subdirs(&root.join("steamapps/common/Steam Controller Configs"))
        .into_iter()
        .map(|d| d.join("config"))
        .filter(|d| d.is_dir())
        .collect()
}

/// steamapps of every library.
fn libraries(root: &Path) -> Vec<PathBuf> {
    let steamapps = root.join("steamapps");
    let mut out = vec![steamapps.clone()];
    if let Ok(text) = std::fs::read_to_string(steamapps.join("libraryfolders.vdf")) {
        out.extend(text.lines().filter_map(|line| {
            let rest = line.trim().strip_prefix("\"path\"")?;
            let path = rest.trim().strip_prefix('"')?.strip_suffix('"')?;
            Some(Path::new(path).join("steamapps"))
        }));
    }
    out.dedup();
    out
}

/// Installed game names, all libraries.
fn game_names(root: &Path) -> HashMap<u32, String> {
    libraries(root)
        .iter()
        .flat_map(|dir| files(dir))
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?;
            let app = name
                .strip_prefix("appmanifest_")?
                .strip_suffix(".acf")?
                .parse()
                .ok()?;
            let text = std::fs::read_to_string(&path).ok()?;
            Some((app, field(&text, "name")?))
        })
        .collect()
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    out.sort();
    out
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    out.sort();
    out
}

/// File start, if a controller mapping.
fn mapping_head(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut bytes = Vec::with_capacity(HEAD);
    std::fs::File::open(path)
        .ok()?
        .take(HEAD as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    is_mapping(&text).then_some(text)
}

/// Root key is controller_mappings.
pub(crate) fn is_mapping(text: &str) -> bool {
    text.trim_start_matches('\u{feff}')
        .trim_start()
        .starts_with("\"controller_mappings\"")
}

/// First `"key" "value"` pair's value.
pub(crate) fn field(text: &str, key: &str) -> Option<String> {
    let quoted = format!("\"{key}\"");
    text.lines().find_map(|line| {
        let rest = line.trim().strip_prefix(&quoted)?;
        let value = rest.trim().strip_prefix('"')?.strip_suffix('"')?;
        Some(value.to_string())
    })
}

/// Title, unless a localisation token.
pub(crate) fn title(head: &str) -> Option<String> {
    field(head, "title").filter(|t| !t.is_empty() && !t.starts_with('#'))
}

/// desktop_neptune to Desktop Neptune.
fn words(stem: &str) -> String {
    stem.split(['_', '-'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Lowercase id: letters, digits, dashes.
pub(crate) fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// Steam's layout for a running game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GamePick {
    #[serde(flatten)]
    pub layout: SteamLayout,
    /// Why this one, for people.
    pub reason: String,
}

/// Choice, own save, default, other saves.
pub fn for_app(app: u32, kind: PadKind) -> Option<GamePick> {
    for_app_in(&roots(), app, kind)
}

/// for_app over given Steam roots.
fn for_app_in(roots: &[PathBuf], app: u32, kind: PadKind) -> Option<GamePick> {
    let controller = kind.steam_type();
    let names = roots.iter().flat_map(|r| game_names(r)).collect();
    for root in roots {
        let root = root.as_path();
        let accounts = active_first(root);
        let pick = accounts
            .iter()
            .find_map(|c| chosen(root, c, app, controller, &names))
            .or_else(|| {
                accounts
                    .iter()
                    .find_map(|c| own_save(c, app, Some(controller), &names))
            })
            .or_else(|| steam_default(root, app, kind, &names))
            .or_else(|| accounts.iter().find_map(|c| own_save(c, app, None, &names)));
        if pick.is_some() {
            return pick;
        }
    }
    None
}

/// Account configs, most recent login first.
fn active_first(root: &Path) -> Vec<PathBuf> {
    let mut configs = account_configs(root);
    if let Some(account) = recent_account(root) {
        let wanted = account.to_string();
        configs.sort_by_key(|c| {
            c.parent()
                .and_then(|a| a.file_name())
                .is_none_or(|n| n.to_str() != Some(wanted.as_str()))
        });
    }
    configs
}

/// Account id of the latest login.
fn recent_account(root: &Path) -> Option<u64> {
    let text = std::fs::read_to_string(root.join("config/loginusers.vdf")).ok()?;
    let (_, users) = crate::kv::parse_root(&text).ok()?;
    let (id, _) = users.obj_pairs().max_by_key(|(_, u)| {
        let recent = u.str("MostRecent") == Some("1");
        let stamp: u64 = u.str("Timestamp").and_then(|t| t.parse().ok()).unwrap_or(0);
        (recent, stamp)
    })?;
    id.parse::<u64>().ok()?.checked_sub(STEAM_ID_BASE)
}

/// SteamID64 of account zero.
const STEAM_ID_BASE: u64 = 76_561_197_960_265_728;

/// What Steam has selected for it.
fn chosen(
    root: &Path,
    config: &Path,
    app: u32,
    controller: &str,
    names: &HashMap<u32, String>,
) -> Option<GamePick> {
    let path = config.join(format!("configset_{controller}.vdf"));
    let set = ConfigSet::parse(&std::fs::read_to_string(path).ok()?).ok()?;
    let key = app.to_string();
    let (_, choice) = set.entries.into_iter().find(|(a, _)| *a == key)?;
    match choice {
        Selection::Autosave => own_save(config, app, Some(controller), names),
        Selection::Workshop(id) => workshop_file(root, id).map(|layout| GamePick {
            layout,
            reason: "your Steam choice (workshop)".into(),
        }),
        Selection::Template(name) => template_file(root, &name).map(|layout| GamePick {
            layout,
            reason: "your Steam choice (template)".into(),
        }),
        Selection::Other { .. } => None,
    }
}

/// Saved layout; None takes any type.
fn own_save(
    config: &Path,
    app: u32,
    controller: Option<&str>,
    names: &HashMap<u32, String>,
) -> Option<GamePick> {
    let saves: Vec<PathBuf> = files(&config.join(app.to_string()))
        .into_iter()
        .filter(|p| mapping_head(p).is_some() && has_presets(p))
        .collect();
    let path = match controller {
        Some(wanted) => saves.into_iter().find(|p| {
            mapping_head(p)
                .and_then(|h| field(&h, "controller_type"))
                .as_deref()
                == Some(wanted)
        })?,
        None => saves.into_iter().next()?,
    };
    let head = mapping_head(&path)?;
    let stem = path.file_stem()?.to_str()?.to_string();
    let controller_type = field(&head, "controller_type");
    Some(GamePick {
        layout: SteamLayout {
            kind: Kind::User,
            title: title(&head).unwrap_or_else(|| match &controller_type {
                Some(c) => format!("My layout ({})", controller_label(c)),
                None => words(&stem),
            }),
            controller: controller_type,
            game: names.get(&app).cloned(),
            app: Some(app),
            id: slug(&format!("steam-{app}-{stem}")),
            path,
        },
        reason: match controller {
            Some(_) => "your Steam layout".into(),
            None => "your Steam layout, other controller".into(),
        },
    })
}

/// Steam's default, from appinfo.
fn steam_default(
    root: &Path,
    app: u32,
    kind: PadKind,
    names: &HashMap<u32, String>,
) -> Option<GamePick> {
    let controller = kind.steam_type();
    let info = crate::appinfo::input_config(&root.join("appcache/appinfo.vdf"), app)?;
    let index = info.template_index?;
    let developer = || {
        let order = [
            controller,
            "controller_steamcontroller_gordon",
            "controller_xboxone",
        ];
        let mut details = info.config_details.clone();
        details.sort_by_key(|(_, kind)| {
            order
                .iter()
                .position(|o| kind.as_deref() == Some(*o))
                .unwrap_or(order.len())
        });
        details
            .into_iter()
            .find_map(|(id, _)| workshop_file(root, id))
    };
    let picked = match index {
        1 => developer().map(|l| (l, "Steam default, by the developer".to_string())),
        13 => manifest_config(root, app, info.manifest_path.as_deref(), controller)
            .map(|l| (l, "game's own Steam Input layout".to_string())),
        _ => None,
    };
    let (mut layout, reason) = match picked {
        Some(p) => p,
        None => {
            let name = match index {
                2 | 12 => "gamepad_fps.vdf",
                4 | 5 => "gamepad_joystick.vdf",
                6 => "wasd.vdf",
                _ => "gamepad+mouse.vdf",
            };
            let layout = default_template(root, kind, name)?;
            (layout, "Steam default".to_string())
        }
    };
    layout.app = Some(app);
    layout.game = names.get(&app).cloned();
    Some(GamePick { layout, reason })
}

/// Game's manifest, layout for controller.
fn manifest_config(
    root: &Path,
    app: u32,
    manifest: Option<&str>,
    controller: &str,
) -> Option<SteamLayout> {
    let dir = install_dir(root, app)?;
    let manifest = dir.join(manifest?.replace('\\', "/"));
    let text = std::fs::read_to_string(&manifest).ok()?;
    let (_, obj) = crate::kv::parse_root(&text).ok()?;
    let configs = obj.obj("configurations")?;
    let order = [
        controller,
        "controller_steamcontroller_gordon",
        "controller_xboxone",
        "controller_generic",
    ];
    let path = order
        .iter()
        .find_map(|c| configs.obj(c))
        .or_else(|| configs.obj_pairs().next().map(|(_, o)| o))?
        .obj_pairs()
        .find_map(|(_, entry)| entry.str("path"))?;
    let path = manifest.parent()?.join(path.replace('\\', "/"));
    let head = mapping_head(&path)?;
    Some(SteamLayout {
        kind: Kind::Default,
        title: title(&head).unwrap_or_else(|| "Game layout".into()),
        controller: field(&head, "controller_type"),
        app: Some(app),
        game: None,
        id: slug(&format!("steam-{app}-game")),
        path,
    })
}

/// steamapps/common/<installdir> of an app.
fn install_dir(root: &Path, app: u32) -> Option<PathBuf> {
    libraries(root).into_iter().find_map(|lib| {
        let text = std::fs::read_to_string(lib.join(format!("appmanifest_{app}.acf"))).ok()?;
        Some(lib.join("common").join(field(&text, "installdir")?))
    })
}

/// A workshop download, if present.
fn workshop_file(root: &Path, id: u64) -> Option<SteamLayout> {
    let dir = root
        .join("steamapps/workshop/content")
        .join(CONFIGS_APP)
        .join(id.to_string());
    let path = files(&dir)
        .into_iter()
        .find(|p| mapping_head(p).is_some() && has_presets(p))?;
    let head = mapping_head(&path)?;
    Some(SteamLayout {
        kind: Kind::Workshop,
        title: title(&head).unwrap_or_else(|| format!("Workshop {id}")),
        controller: field(&head, "controller_type"),
        app: None,
        game: None,
        id: format!("steam-workshop-{id}"),
        path,
    })
}

/// Closest family's template, then generic.
fn default_template(root: &Path, kind: PadKind, name: &str) -> Option<SteamLayout> {
    kind.template_families()
        .iter()
        .map(|family| format!("controller_{family}_{name}"))
        .chain([name.to_string()])
        .find_map(|file| template_file(root, &file))
}

/// A controller_base template by file name.
fn template_file(root: &Path, name: &str) -> Option<SteamLayout> {
    let path = root.join("controller_base/templates").join(name);
    let head = mapping_head(&path).filter(|_| has_presets(&path))?;
    let (family, label, id) = crate::templates::describe(name)?;
    Some(SteamLayout {
        kind: Kind::Preset,
        title: title(&head).unwrap_or(format!("{family} {label}")),
        controller: field(&head, "controller_type"),
        app: None,
        game: None,
        id,
        path,
    })
}

#[cfg(test)]
mod tests;
