use super::super::*;

#[test]
fn wine_exe_path_becomes_name() {
    let cmd = b"Z:\\home\\alex\\Games\\Path of Exile 2\\PathOfExileSteam.exe\0--nopatch\0";
    let p = from_cmdline(42, cmd, "PathOfExileStea").unwrap();
    assert_eq!(p.name, "PathOfExileSteam.exe");
    assert_eq!(p.game, "exe:pathofexilesteam.exe");
    assert!(p.likely_game);
    assert_eq!(
        p.command,
        "Z:\\home\\alex\\Games\\Path of Exile 2\\PathOfExileSteam.exe --nopatch"
    );
}

#[test]
fn native_paths_and_helpers() {
    let native = from_cmdline(
        1,
        b"/home/a/.steam/steam/steamapps/common/Game/bin/game\0",
        "game",
    )
    .unwrap();
    assert_eq!(native.name, "game");
    assert!(native.likely_game);
    let shell = from_cmdline(2, b"/usr/bin/zsh\0", "zsh").unwrap();
    assert!(!shell.likely_game);
    let helper = from_cmdline(3, b"C:\\windows\\system32\\services.exe\0", "services.exe").unwrap();
    assert!(!helper.likely_game);
    assert!(from_cmdline(4, b"", "kworker").is_none());
}

#[test]
fn find_matches_exe_games_only() {
    let p = from_cmdline(7, b"C:\\x\\Game.EXE\0", "Game.EXE").unwrap();
    let all = [p];
    assert_eq!(find("exe:game.exe", &all), Some(7));
    assert_eq!(find("steam:123", &all), None);
}

#[test]
fn steam_app_from_environment() {
    let env = b"HOME=/home/a\0SteamAppId=2694490\0STEAM_COMPAT_APP_ID=2694490\0";
    assert_eq!(steam_app(env), Some(2694490));
    assert_eq!(steam_app(b"SteamAppId=0\0"), None);
    assert_eq!(steam_app(b"PATH=/bin\0"), None);
    let cmd = b"C:\\Games\\PathOfExileSteam.exe\0";
    let p = from_proc(9, cmd, "x", env).unwrap();
    assert_eq!(p.game, "steam:2694490");
    let helper = from_proc(8, b"C:\\windows\\system32\\winedevice.exe\0", "x", env).unwrap();
    let all = [helper, p];
    assert_eq!(find("steam:2694490", &all), Some(9));
    assert_eq!(find("steam:1", &all), None);
}

#[test]
fn proton_game_beats_wine_helpers() {
    let env = b"SteamAppId=2694490\0";
    let lsass = from_proc(5, b"C:\\windows\\system32\\lsass.exe\0", "x", env).unwrap();
    let xalia = from_proc(
        6,
        b"\\\\?\\Z:\\home\\a\\.local\\share\\Steam\\compatibilitytools.d\\GE\\xalia.exe\0",
        "xalia.exe",
        env,
    )
    .unwrap();
    let game = from_proc(
        7,
        b"Z:\\home\\a\\.local\\share\\Steam\\steamapps\\common\\Path of Exile 2\\PathOfExileSteam.exe\0--nopatch\0",
        "Main",
        env,
    )
    .unwrap();
    assert!(!lsass.likely_game && !xalia.likely_game && game.likely_game);
    let all = [lsass, xalia, game];
    assert_eq!(find("steam:2694490", &all), Some(7));
    assert_eq!(
        running_steam_game(&all),
        Some(("steam:2694490".to_string(), 7))
    );
    assert_eq!(running_steam_game(&all[..2]), None);
}
