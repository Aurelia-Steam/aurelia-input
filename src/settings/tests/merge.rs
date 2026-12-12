use super::super::*;
use serde_json::json;

#[test]
fn empty_file_gives_defaults() {
    let s: Settings = serde_json::from_str("{}").unwrap();
    assert_eq!(s, Settings::default());
    assert!(s.problems().is_empty());
}

#[test]
fn patch_changes_only_named_keys() {
    let s = Settings::default()
        .merged(&json!({ "tuning": { "stick_mouse_deadzone": 0.1 }, "popup": { "ms": 2000 } }))
        .unwrap();
    assert_eq!(s.tuning.stick_mouse_deadzone, 0.1);
    assert_eq!(
        s.tuning.haptic_tick_distance,
        Tuning::default().haptic_tick_distance
    );
    assert_eq!(s.popup.ms, 2000);
    assert!(s.chime.enabled);
}

#[test]
fn null_resets_to_default() {
    let s = Settings::default()
        .merged(&json!({ "gamepad_layout": "menus" }))
        .unwrap();
    assert_eq!(s.gamepad_layout.as_deref(), Some("menus"));
    let back = s.merged(&json!({ "gamepad_layout": null })).unwrap();
    assert_eq!(back.gamepad_layout, None);
}

#[test]
fn bad_values_are_refused() {
    let err = Settings::default()
        .merged(&json!({ "tuning": { "stick_mouse_deadzone": 2.0 } }))
        .unwrap_err();
    assert!(err.contains("stick_mouse_deadzone"), "{err}");
    assert!(
        Settings::default()
            .merged(&json!({ "start_mode": "sideways" }))
            .is_err()
    );
}

#[test]
fn floats_print_short() {
    let text = serde_json::to_string(&Settings::default()).unwrap();
    assert!(text.contains("\"haptic_tick_distance\":0.09,"), "{text}");
    assert!(text.contains("\"stick_mouse_deadzone\":0.07,"), "{text}");
}
