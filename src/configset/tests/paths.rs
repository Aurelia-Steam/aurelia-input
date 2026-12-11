use super::super::*;

#[test]
fn relative_paths_match_steam_layout() {
    assert_eq!(
        configset_path(96573820, "controller_ps5"),
        "96573820/config/configset_controller_ps5.vdf"
    );
    assert_eq!(
        autosave_path(96573820, "1942280", "controller_xboxone"),
        "96573820/config/1942280/controller_xboxone.vdf"
    );
}

#[test]
fn cloud_names_round_trip() {
    let name = cloud_name("1/config/configset_controller_ps5.vdf");
    assert_eq!(name, "%GameInstall%1/config/configset_controller_ps5.vdf");
    assert_eq!(
        relative_path(&name),
        Some("1/config/configset_controller_ps5.vdf")
    );
    assert_eq!(relative_path("%gameinstall%x"), Some("x"));
    assert_eq!(relative_path("personalization.vdf"), None);
    assert_eq!(relative_path("%Game"), None);
}
