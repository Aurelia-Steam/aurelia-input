use super::*;

#[test]
fn first_set_is_current_by_default() {
    assert_eq!(engine().current_set(), Some(SetHandle(1)));
}

#[test]
fn activate_set_only_takes_sets() {
    let mut e = engine();
    let menu = set(&e, "Menu");
    assert!(e.activate_set(menu));
    assert_eq!(e.current_set(), Some(menu));
    assert!(!e.activate_set(set(&e, "Precision")));
    assert!(!e.activate_set(SetHandle(0)));
    assert_eq!(e.current_set(), Some(menu));
}

#[test]
fn layer_stack() {
    let mut e = engine();
    let precision = set(&e, "Precision");
    assert!(!e.activate_layer(set(&e, "Menu")));
    assert!(e.activate_layer(precision));
    assert!(e.activate_layer(precision));
    assert_eq!(e.active_layers(), [precision]);
    assert!(e.deactivate_layer(precision));
    assert!(!e.deactivate_layer(precision));
    e.activate_layer(precision);
    e.deactivate_all_layers();
    assert!(e.active_layers().is_empty());
}

#[test]
fn empty_manifest_has_no_current_set() {
    let config = ControllerConfig::parse("\"controller_mappings\" { }").unwrap();
    let mut e = Engine::new(config);
    assert_eq!(e.current_set(), None);
    e.update(&PadState::default());
}
