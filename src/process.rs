//! Running processes, for game picking.
//!
//! Game ids: steam:<appid> or exe:<name>.

use serde::Serialize;

/// Game id prefix for executables.
pub const EXE_PREFIX: &str = "exe:";
/// Game id prefix for Steam apps.
pub const STEAM_PREFIX: &str = "steam:";
/// Env vars Steam and Proton set.
const APP_ENV: &[&str] = &["SteamAppId", "STEAM_COMPAT_APP_ID", "SteamGameId"];

/// One running process.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProcessInfo {
    pub pid: u32,
    /// Executable file name.
    pub name: String,
    /// Full command line, spaces joined.
    pub command: String,
    /// Steam app from environment.
    pub steam_app: Option<u32>,
    /// Game id: steam app, else exe.
    pub game: String,
    /// Looks like a game.
    pub likely_game: bool,
}

/// Base name; handles Windows paths.
pub fn exe_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Game id for an executable.
pub fn game_id(exe: &str) -> String {
    format!("{EXE_PREFIX}{}", exe.to_lowercase())
}

/// Heuristic: Windows exe or game folder.
pub fn likely_game(name: &str, command: &str) -> bool {
    let lower = command.to_lowercase().replace('\\', "/");
    // Wine and Proton internals.
    let tool_dirs = [
        "c:/windows/",
        "/compatibilitytools.d/",
        "/steamapps/common/proton",
        "/steamapps/common/steamlinuxruntime",
    ];
    if tool_dirs.iter().any(|d| lower.contains(d)) {
        return false;
    }
    let helper = [
        "steam.exe",
        "steamwebhelper.exe",
        "services.exe",
        "winedevice.exe",
        "explorer.exe",
        "plugplay.exe",
        "svchost.exe",
        "rpcss.exe",
        "tabtip.exe",
        "wineboot.exe",
        "conhost.exe",
        "start.exe",
        "lsass.exe",
        "xalia.exe",
    ];
    let name = name.to_lowercase();
    if helper.contains(&name.as_str()) || name.ends_with("crashhandler.exe") {
        return false;
    }
    name.ends_with(".exe")
        || lower.contains("/steamapps/common/")
        || lower.contains("/games/")
        || lower.contains("/heroic/")
}

/// Higher is more game-like.
fn rank(p: &ProcessInfo) -> u8 {
    let installed = p
        .command
        .to_lowercase()
        .replace('\\', "/")
        .contains("/steamapps/common/");
    match (p.likely_game, installed) {
        (true, true) => 2,
        (true, false) => 1,
        _ => 0,
    }
}

/// Any running Steam game.
pub fn running_steam_game(processes: &[ProcessInfo]) -> Option<(String, u32)> {
    processes
        .iter()
        .filter(|p| p.steam_app.is_some() && rank(p) == 2)
        .map(|p| (p.game.clone(), p.pid))
        .next()
}

/// Steam app id from environ bytes.
pub fn steam_app(environ: &[u8]) -> Option<u32> {
    let vars: Vec<(&[u8], &[u8])> = environ
        .split(|&b| b == 0)
        .filter_map(|kv| {
            let at = kv.iter().position(|&b| b == b'=')?;
            Some((&kv[..at], &kv[at + 1..]))
        })
        .collect();
    APP_ENV.iter().find_map(|name| {
        let (_, value) = vars.iter().find(|(k, _)| *k == name.as_bytes())?;
        let id: u32 = std::str::from_utf8(value).ok()?.trim().parse().ok()?;
        // Non-Steam shortcuts use 0.
        (id != 0).then_some(id)
    })
}

/// Process from cmdline and environ.
pub fn from_proc(pid: u32, cmdline: &[u8], comm: &str, environ: &[u8]) -> Option<ProcessInfo> {
    let mut info = from_cmdline(pid, cmdline, comm)?;
    info.steam_app = steam_app(environ);
    if let Some(app) = info.steam_app {
        info.game = format!("{STEAM_PREFIX}{app}");
    }
    Some(info)
}

/// Process from cmdline bytes.
pub fn from_cmdline(pid: u32, cmdline: &[u8], comm: &str) -> Option<ProcessInfo> {
    let args: Vec<String> = cmdline
        .split(|&b| b == 0)
        .filter(|a| !a.is_empty())
        .map(|a| String::from_utf8_lossy(a).into_owned())
        .collect();
    let first = args.first()?;
    // Wine puts the exe first.
    let name = match exe_name(first) {
        "" => comm.trim(),
        n => n,
    }
    .to_string();
    let command = args.join(" ");
    Some(ProcessInfo {
        pid,
        steam_app: None,
        game: game_id(&name),
        likely_game: likely_game(&name, &command),
        name,
        command,
    })
}

/// This user's processes, by name.
#[cfg(target_os = "linux")]
pub fn list() -> Vec<ProcessInfo> {
    use std::os::unix::fs::MetadataExt;
    let Ok(me) = std::fs::metadata("/proc/self").map(|m| m.uid()) else {
        return Vec::new();
    };
    let mut out: Vec<ProcessInfo> = Vec::new();
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return out;
    };
    for entry in dir.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        let path = entry.path();
        if entry.metadata().ok().map(|m| m.uid()) != Some(me) {
            continue;
        }
        let Ok(cmdline) = std::fs::read(path.join("cmdline")) else {
            continue;
        };
        let comm = std::fs::read_to_string(path.join("comm")).unwrap_or_default();
        let environ = std::fs::read(path.join("environ")).unwrap_or_default();
        if let Some(info) = from_proc(pid, &cmdline, &comm, &environ) {
            out.push(info);
        }
    }
    out
}

/// One row per game id, newest.
pub fn distinct(mut processes: Vec<ProcessInfo>) -> Vec<ProcessInfo> {
    processes.sort_by(|a, b| {
        (&a.game, !a.likely_game, std::cmp::Reverse(a.pid)).cmp(&(
            &b.game,
            !b.likely_game,
            std::cmp::Reverse(b.pid),
        ))
    });
    processes.dedup_by(|later, first| later.game == first.game);
    processes.sort_by_key(|p| p.name.to_lowercase());
    processes
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn list() -> Vec<ProcessInfo> {
    Vec::new()
}

/// Every process we may open.
///
/// Windows hides other environments;
/// Steam apps come from appmanifests.
#[cfg(windows)]
pub fn list() -> Vec<ProcessInfo> {
    let mut apps = std::collections::HashMap::new();
    crate::platform::processes()
        .into_iter()
        .map(|(pid, name, path)| {
            let steam_app = steam_app_of(&path, &mut apps);
            let installed = steam_install(&path).is_some();
            let mut info = ProcessInfo {
                pid,
                game: game_id(&name),
                // Every app is an .exe here.
                likely_game: installed || likely_game(&name, &path) && in_game_dir(&path),
                steam_app,
                name,
                command: path,
            };
            if let Some(app) = steam_app {
                info.game = format!("{STEAM_PREFIX}{app}");
            }
            info
        })
        .collect()
}

/// Folders games install to.
pub fn in_game_dir(path: &str) -> bool {
    let lower = path.to_lowercase().replace('\\', "/");
    [
        "/games/",
        "/heroic/",
        "/epic games/",
        "/gog galaxy/",
        "/steamapps/common/",
    ]
    .iter()
    .any(|d| lower.contains(d))
}

/// Steam library and install folder.
pub fn steam_install(path: &str) -> Option<(String, String)> {
    let unified = path.replace('\\', "/");
    let lower = unified.to_lowercase();
    let at = lower.find("/steamapps/common/")?;
    let library = unified[..at + "/steamapps".len()].to_string();
    let rest = &unified[at + "/steamapps/common/".len()..];
    let dir = rest.split('/').next().filter(|d| !d.is_empty())?;
    Some((library, dir.to_string()))
}

/// App id whose installdir holds path.
#[cfg(windows)]
fn steam_app_of(
    path: &str,
    cache: &mut std::collections::HashMap<String, Vec<(String, u32)>>,
) -> Option<u32> {
    let (library, dir) = steam_install(path)?;
    let apps = cache
        .entry(library.to_lowercase())
        .or_insert_with(|| manifests(std::path::Path::new(&library)));
    apps.iter()
        .find(|(d, _)| d.eq_ignore_ascii_case(&dir))
        .map(|&(_, app)| app)
}

/// installdir and appid per manifest.
#[cfg(windows)]
fn manifests(steamapps: &std::path::Path) -> Vec<(String, u32)> {
    let Ok(entries) = std::fs::read_dir(steamapps) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            name.starts_with("appmanifest_") && name.ends_with(".acf")
        })
        .filter_map(|e| {
            let text = std::fs::read_to_string(e.path()).ok()?;
            let (_, root) = crate::kv::parse_root(&text).ok()?;
            let app = root.str("appid")?.parse().ok()?;
            Some((root.str("installdir")?.to_string(), app))
        })
        .collect()
}

/// Running pid for a game id.
pub fn find(game: &str, processes: &[ProcessInfo]) -> Option<u32> {
    if let Some(app) = game.strip_prefix(STEAM_PREFIX) {
        let app: u32 = app.parse().ok()?;
        // Prefer the game over helpers.
        return processes
            .iter()
            .filter(|p| p.steam_app == Some(app))
            .min_by_key(|p| std::cmp::Reverse(rank(p)))
            .map(|p| p.pid);
    }
    let exe = game.strip_prefix(EXE_PREFIX)?;
    processes
        .iter()
        .find(|p| p.name.to_lowercase() == exe)
        .map(|p| p.pid)
}

#[cfg(test)]
mod tests;
