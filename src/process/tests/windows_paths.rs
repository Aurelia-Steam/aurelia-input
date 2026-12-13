use super::super::*;

#[test]
fn steam_install_splits_library_and_dir() {
    let path = r"D:\SteamLibrary\steamapps\common\Hades II\Ship\Hades2.exe";
    assert_eq!(
        steam_install(path),
        Some((
            "D:/SteamLibrary/steamapps".to_string(),
            "Hades II".to_string()
        ))
    );
    assert_eq!(steam_install(r"C:\Windows\explorer.exe"), None);
}

#[test]
fn game_dirs_beat_plain_programs() {
    assert!(in_game_dir(r"C:\Program Files\Epic Games\Fortnite\a.exe"));
    assert!(in_game_dir(r"D:\Games\Celeste\Celeste.exe"));
    assert!(!in_game_dir(
        r"C:\Program Files\Mozilla Firefox\firefox.exe"
    ));
}
