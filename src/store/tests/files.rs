use super::super::*;
use crate::layout::{Action, Bind, SourceMap};

/// Fresh folder per test.
fn store(name: &str) -> Store {
    let dir =
        std::env::temp_dir().join(format!("aurelia-input-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    Store::new(dir)
}

fn menus() -> Layout {
    Layout {
        name: "Menus".into(),
        sources: [(
            "button_diamond".to_string(),
            SourceMap {
                mode: "four_buttons".into(),
                inputs: [(
                    "button_a".to_string(),
                    vec![Bind::press(Action::Key("RETURN".into()))],
                )]
                .into(),
                ..SourceMap::default()
            },
        )]
        .into(),
        ..Layout::default()
    }
}

#[test]
fn ids_are_plain() {
    assert!(valid_id("heroic-menus_2.0"));
    assert!(!valid_id("Menus"));
    assert!(!valid_id("../x"));
    assert!(!valid_id(""));
    assert!(!valid_id(".hidden"));
}

#[test]
fn builtin_desktop_checks_clean() {
    let s = store("builtin");
    let desktop = s.layout("desktop").unwrap();
    assert_eq!(check(&desktop), Check::default());
    let ids: Vec<_> = s.layouts().into_iter().map(|e| e.id).collect();
    assert_eq!(ids, ["passthrough", "desktop"]);
}

#[test]
fn put_get_delete_round_trip() {
    let s = store("roundtrip");
    assert!(s.put_layout("menus", &menus()).unwrap().is_ok());
    assert_eq!(s.layout("menus").unwrap(), menus());
    let row = s.layouts().into_iter().find(|e| e.id == "menus").unwrap();
    assert_eq!(row.origin, Origin::User);
    assert!(s.delete_layout("menus").unwrap());
    assert!(s.layout("menus").is_err());
    let _ = fs::remove_dir_all(s.root());
}

#[test]
fn user_file_overrides_builtin() {
    let s = store("override");
    s.put_layout("desktop", &menus()).unwrap();
    let row = s.layouts().into_iter().find(|e| e.id == "desktop").unwrap();
    assert_eq!(row.origin, Origin::Override);
    assert_eq!(row.name, "Menus");
    s.delete_layout("desktop").unwrap();
    assert_eq!(s.layout("desktop").unwrap().name, "Desktop");
    let _ = fs::remove_dir_all(s.root());
}

#[test]
fn bad_layout_is_not_saved() {
    let s = store("bad");
    let mut bad = menus();
    bad.sources.get_mut("button_diamond").unwrap().mode = "flying".into();
    assert!(!s.put_layout("bad", &bad).unwrap().is_ok());
    assert!(s.layout("bad").is_err());
}

#[test]
fn games_need_existing_layouts() {
    let s = store("games");
    assert!(s.set_game("heroic:legendary:Quail", Some("nope")).is_err());
    s.set_game("heroic:legendary:Quail", Some("desktop"))
        .unwrap();
    s.set_game("steam:1942280", Some("passthrough")).unwrap();
    assert_eq!(s.games().unwrap().len(), 2);
    s.set_game("steam:1942280", None).unwrap();
    assert_eq!(s.games().unwrap().len(), 1);
    let _ = fs::remove_dir_all(s.root());
}

#[test]
fn settings_default_then_saved() {
    let s = store("settings");
    assert_eq!(s.settings().unwrap(), Settings::default());
    let mut changed = Settings::default();
    changed.popup.enabled = false;
    s.save_settings(&changed).unwrap();
    assert_eq!(s.settings().unwrap(), changed);
    assert!(s.settings_modified().is_some());
    let _ = fs::remove_dir_all(s.root());
}
