use super::super::*;
use super::{ACTIONS, EMULATION};

#[test]
fn action_config() {
    assert_eq!(
        ControllerConfig::parse(ACTIONS).unwrap().kind(),
        ConfigKind::Actions
    );
}

#[test]
fn emulation_config() {
    assert_eq!(
        ControllerConfig::parse(EMULATION).unwrap().kind(),
        ConfigKind::Emulation
    );
}

#[test]
fn mixed_config() {
    let text = ACTIONS.replace("game_action Menu Confirm", "key_press RETURN");
    assert_eq!(
        ControllerConfig::parse(&text).unwrap().kind(),
        ConfigKind::Mixed
    );
}

#[test]
fn empty_config() {
    let c = ControllerConfig::parse("\"controller_mappings\" { \"version\" \"3\" }").unwrap();
    assert_eq!(c.kind(), ConfigKind::Empty);
}

#[test]
fn game_action_binding_alone_counts() {
    // Flag-free detection, like real files.
    let text = "\"controller_mappings\" { \"group\" { \"id\" \"0\" \"inputs\" { \"button_a\" { \"activators\" { \"Full_Press\" { \"bindings\" { \"binding\" \"game_action Set A\" } } } } } } }";
    assert_eq!(
        ControllerConfig::parse(text).unwrap().kind(),
        ConfigKind::Actions
    );
}

#[test]
fn mouse_mode_without_bindings_is_emulation() {
    let text = "\"controller_mappings\" { \"actions\" { \"Default\" { \"legacy_set\" \"1\" } } \"group\" { \"id\" \"0\" \"mode\" \"absolute_mouse\" } \"preset\" { \"id\" \"0\" \"name\" \"Default\" \"group_source_bindings\" { \"0\" \"right_trackpad active\" } } }";
    assert_eq!(
        ControllerConfig::parse(text).unwrap().kind(),
        ConfigKind::Emulation
    );
}

#[test]
fn direct_modes_in_action_sets_do_not_count() {
    let text = ACTIONS.replace(
        "\"mode\"\t\t\"four_buttons\"\n\t\t\"inputs\"",
        "\"mode\"\t\t\"trigger\"\n\t\t\"inputs\"",
    );
    assert_eq!(
        ControllerConfig::parse(&text).unwrap().kind(),
        ConfigKind::Actions
    );
}

#[test]
fn creator_minus_one_is_none() {
    let c = ControllerConfig::parse("\"controller_mappings\" { \"creator\" \"-1\" }").unwrap();
    assert_eq!(c.creator, None);
}

#[test]
fn layer_inherits_parent_set() {
    // Steam marks such layers legacy.
    let text = "\"controller_mappings\" { \"actions\" { \"Fly\" { \"legacy_set\" \"0\" \"Button\" { \"fire\" \"#Fire\" } } } \"action_layers\" { \"Boost\" { \"legacy_set\" \"1\" \"set_layer\" \"1\" \"parent_set_name\" \"Fly\" } } \"group\" { \"id\" \"0\" \"mode\" \"trigger\" } \"preset\" { \"id\" \"0\" \"name\" \"Boost\" \"group_source_bindings\" { \"0\" \"left_trigger active\" } } }";
    assert_eq!(
        ControllerConfig::parse(text).unwrap().kind(),
        ConfigKind::Actions
    );
}
