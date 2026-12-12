use super::super::*;

#[test]
fn game_env_allows_steam_pad_and_hides_tritons() {
    let [allow, ignore] = steam_game_env(None);
    assert_eq!(
        allow,
        ("SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD", "1".into())
    );
    assert_eq!(ignore.0, "SDL_GAMECONTROLLER_IGNORE_DEVICES");
    assert!(ignore.1.starts_with("0x28DE/0x1302,"), "{}", ignore.1);
    assert!(ignore.1.contains("0x28DE/0x1304"));
    let [_, kept] = steam_game_env(Some("0x045E/0x028E"));
    assert!(kept.1.starts_with("0x045E/0x028E,0x28DE/"), "{}", kept.1);
}
