use super::super::*;

const PAD: &str = include_str!("../../engine/tests/fixtures/pad.vdf");

/// Fresh fake Steam root.
fn root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("steam-pick-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("controller_base/templates")).unwrap();
    let templates = dir.join("controller_base/templates");
    std::fs::write(templates.join("wasd.vdf"), PAD).unwrap();
    std::fs::write(templates.join("controller_neptune_wasd.vdf"), PAD).unwrap();
    std::fs::write(
        templates.join("gamepad_fps.vdf"),
        "\"controller_mappings\"\n{\n}\n",
    )
    .unwrap();
    dir
}

/// Saves a layout for an account.
fn save(root: &Path, account: &str, app: u32, file: &str, controller: &str) {
    let dir = root.join(format!(
        "steamapps/common/Steam Controller Configs/{account}/config/{app}"
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let text = PAD.replace("controller_triton", controller);
    std::fs::write(dir.join(file), text).unwrap();
}

#[test]
fn own_save_for_this_controller() {
    let root = root("own");
    save(&root, "1", 10, "a.vdf", "controller_ps5");
    save(&root, "1", 10, "b.vdf", "controller_triton");
    let pick = for_app_in(std::slice::from_ref(&root), 10, PadKind::SteamController).unwrap();
    assert_eq!(pick.layout.path.file_name().unwrap(), "b.vdf");
    assert_eq!(pick.layout.kind, Kind::User);
    assert_eq!(pick.reason, "your Steam layout");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn other_controller_save_is_last_resort() {
    let root = root("other");
    save(&root, "1", 10, "a.vdf", "controller_ps5");
    let pick = for_app_in(std::slice::from_ref(&root), 10, PadKind::SteamController).unwrap();
    assert_eq!(pick.reason, "your Steam layout, other controller");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn configset_template_choice_wins() {
    let root = root("set");
    save(&root, "1", 10, "b.vdf", "controller_triton");
    let set = "\"controller_config\"\n{\n\t\"10\"\n\t{\n\t\t\"template\"\t\t\"wasd.vdf\"\n\t}\n}\n";
    let config = root.join("steamapps/common/Steam Controller Configs/1/config");
    std::fs::write(config.join("configset_controller_triton.vdf"), set).unwrap();
    let pick = for_app_in(std::slice::from_ref(&root), 10, PadKind::SteamController).unwrap();
    assert_eq!(pick.layout.path.file_name().unwrap(), "wasd.vdf");
    assert_eq!(pick.reason, "your Steam choice (template)");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn recent_login_picks_account() {
    let root = root("login");
    std::fs::create_dir_all(root.join("config")).unwrap();
    let users = "\"users\"\n{\n\t\"76561197960265738\"\n\t{\n\t\t\"Timestamp\"\t\t\"5\"\n\t}\n\t\"76561197960265748\"\n\t{\n\t\t\"Timestamp\"\t\t\"9\"\n\t}\n}\n";
    std::fs::write(root.join("config/loginusers.vdf"), users).unwrap();
    assert_eq!(recent_account(&root), Some(20));
    save(&root, "10", 10, "a.vdf", "controller_triton");
    save(&root, "20", 10, "b.vdf", "controller_triton");
    let pick = for_app_in(std::slice::from_ref(&root), 10, PadKind::SteamController).unwrap();
    assert_eq!(pick.layout.path.file_name().unwrap(), "b.vdf");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn nothing_known_gives_none() {
    let root = root("none");
    assert!(for_app_in(std::slice::from_ref(&root), 10, PadKind::SteamController).is_none());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn defaults_prefer_deck_templates() {
    let root = root("deck");
    let pick = default_template(&root, PadKind::SteamController, "wasd.vdf").unwrap();
    assert_eq!(
        pick.path.file_name().unwrap(),
        "controller_neptune_wasd.vdf"
    );
    assert!(default_template(&root, PadKind::SteamController, "gamepad_fps.vdf").is_none());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn joycon_defaults_use_their_family() {
    let root = root("joycon");
    let templates = root.join("controller_base/templates");
    let file = "controller_switch_joycon_left_wasd.vdf";
    std::fs::write(templates.join(file), PAD).unwrap();
    let pick = default_template(&root, PadKind::JoyConLeft, "wasd.vdf").unwrap();
    assert_eq!(pick.path.file_name().unwrap(), file);
    let pick = default_template(&root, PadKind::Xbox360, "wasd.vdf").unwrap();
    assert_eq!(pick.path.file_name().unwrap(), "wasd.vdf");
    std::fs::remove_dir_all(root).unwrap();
}
