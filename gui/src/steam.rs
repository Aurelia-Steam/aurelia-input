//! Steam app names from local manifests.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use aurelia_input::kv;

/// Library folders from libraryfolders.vdf.
fn libraries(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![root.join("steamapps")];
    let file = root.join("steamapps/libraryfolders.vdf");
    let Ok(text) = std::fs::read_to_string(file) else {
        return out;
    };
    let Ok((_, folders)) = kv::parse_root(&text) else {
        return out;
    };
    for (_, folder) in folders.obj_pairs() {
        if let Some(path) = folder.str("path") {
            out.push(Path::new(path).join("steamapps"));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// App id to name, installed games.
pub fn app_names() -> HashMap<u32, String> {
    let mut names = HashMap::new();
    let Some(home) = std::env::var_os("HOME") else {
        return names;
    };
    let root = Path::new(&home).join(".local/share/Steam");
    for lib in libraries(&root) {
        let Ok(dir) = std::fs::read_dir(&lib) else {
            continue;
        };
        for entry in dir.flatten() {
            let file = entry.file_name();
            let Some(id) = file
                .to_str()
                .and_then(|n| n.strip_prefix("appmanifest_"))
                .and_then(|n| n.strip_suffix(".acf"))
                .and_then(|n| n.parse::<u32>().ok())
            else {
                continue;
            };
            let Ok(text) = std::fs::read_to_string(entry.path()) else {
                continue;
            };
            if let Some(name) = kv::parse_root(&text)
                .ok()
                .and_then(|(_, app)| app.str("name").map(str::to_string))
            {
                names.insert(id, name);
            }
        }
    }
    names
}

/// Display name for a game id.
pub fn game_label(game: &str, names: &HashMap<u32, String>) -> String {
    if let Some(id) = game.strip_prefix("steam:") {
        let name = id.parse().ok().and_then(|n: u32| names.get(&n));
        return match name {
            Some(name) => format!("{name}  (Steam {id})"),
            None => format!("Steam app {id}"),
        };
    }
    if let Some(exe) = game.strip_prefix("exe:") {
        return format!("{exe}  (executable)");
    }
    game.to_string()
}
