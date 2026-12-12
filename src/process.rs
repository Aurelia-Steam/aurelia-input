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

/// Any running Steam game, assigned or not.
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

#[cfg(not(target_os = "linux"))]
pub fn list() -> Vec<ProcessInfo> {
    Vec::new()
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
