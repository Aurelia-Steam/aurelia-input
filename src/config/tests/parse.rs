use super::super::*;
use super::{ACTIONS, EMULATION};
use crate::binding::Command;

#[test]
fn header_fields() {
    let c = ControllerConfig::parse(EMULATION).unwrap();
    assert_eq!(c.version, Some(3));
    assert_eq!(c.revision, Some(2));
    assert_eq!(c.title.as_deref(), Some("Fixture Gamepad"));
    assert_eq!(c.creator, Some(76561197960265729));
    assert_eq!(c.controller_type.as_deref(), Some("controller_xboxone"));
    assert_eq!(
        c.progenitor.as_deref(),
        Some("template://controller_xboxone_gamepad_joystick.vdf")
    );
    assert!(c.url.unwrap().starts_with("autosave://C:\\Program Files"));
}

#[test]
fn groups_inputs_and_activators() {
    let c = ControllerConfig::parse(EMULATION).unwrap();
    assert_eq!(c.groups.len(), 2);
    let g = c.group(0).unwrap();
    assert_eq!(g.mode, "four_buttons");
    let a = &g.inputs[0];
    assert_eq!(a.name, "button_a");
    assert_eq!(a.activators[0].kind, ActivatorKind::FullPress);
    assert_eq!(a.activators[1].kind, ActivatorKind::DoublePress);
    assert_eq!(a.activators[1].bindings.len(), 2);
    assert_eq!(a.activators[1].bindings[0].label.as_deref(), Some("Dash"));
    assert_eq!(g.inputs[1].activators[0].kind, ActivatorKind::Release);
}

#[test]
fn activator_settings() {
    let c = ControllerConfig::parse(ACTIONS).unwrap();
    let long = &c.group(0).unwrap().inputs[0].activators[1];
    assert_eq!(long.kind, ActivatorKind::LongPress);
    assert_eq!(
        long.settings,
        [("long_press_time".to_string(), "400".to_string())]
    );
}

#[test]
fn analog_game_actions_per_set() {
    let c = ControllerConfig::parse(ACTIONS).unwrap();
    let stick = c.group(1).unwrap();
    assert_eq!(stick.mode, "joystick_move");
    assert_eq!(
        stick.game_actions,
        [("InGame".to_string(), "Move".to_string())]
    );
}

#[test]
fn presets_and_source_flags() {
    let c = ControllerConfig::parse(ACTIONS).unwrap();
    let menu = c.preset("menu").unwrap();
    assert_eq!(menu.id, 1);
    assert_eq!(
        menu.sources[1],
        SourceBinding {
            group: 1,
            source: "joystick".into(),
            active: false,
            modeshift: true
        }
    );
    assert!(c.preset("InGame").unwrap().sources.iter().all(|s| s.active));
}

#[test]
fn bindings_in_file_order() {
    let c = ControllerConfig::parse(EMULATION).unwrap();
    let kinds: Vec<_> = c.bindings().map(|b| &b.command).collect();
    assert_eq!(kinds[0], &Command::Xinput("a".into()));
    assert_eq!(kinds[1], &Command::KeyPress("SPACE".into()));
    assert!(matches!(kinds.last(), Some(Command::ControllerAction(_))));
}

#[test]
fn manifest_and_settings() {
    let c = ControllerConfig::parse(ACTIONS).unwrap();
    assert_eq!(c.manifest.sets.len(), 2);
    assert_eq!(c.manifest.localize("english", "#Title"), "Fixture Game");
    assert_eq!(
        c.settings,
        [("left_trackpad_mode".to_string(), "0".to_string())]
    );
}

#[test]
fn bad_input_fails_cleanly() {
    assert!(matches!(
        ControllerConfig::parse("\"a\" \"b\""),
        Err(Error::Kv(_))
    ));
    let no_id = "\"controller_mappings\" { \"group\" { \"mode\" \"dpad\" } }";
    assert_eq!(
        ControllerConfig::parse(no_id),
        Err(Error::Missing("group id"))
    );
    let bad_rev = "\"controller_mappings\" { \"revision\" \"x\" }";
    assert!(matches!(
        ControllerConfig::parse(bad_rev),
        Err(Error::Number { .. })
    ));
    let bad_binding = "\"controller_mappings\" { \"group\" { \"id\" \"0\" \"inputs\" { \"a\" { \"activators\" { \"Full_Press\" { \"bindings\" { \"binding\" \"game_action x\" } } } } } } }";
    assert!(matches!(
        ControllerConfig::parse(bad_binding),
        Err(Error::Binding { .. })
    ));
}
