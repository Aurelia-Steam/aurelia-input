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
    assert!(
        text.contains("\"haptic_tick_distance\":{\"left\":0.09,\"right\":0.09},"),
        "{text}"
    );
    assert!(text.contains("\"stick_mouse_deadzone\":0.07,"), "{text}");
}

#[test]
fn trackpad_strength_merges_per_side() {
    let base = Settings::default();
    let next = base
        .merged(&serde_json::json!({ "trackpad_strength": { "left": 50 } }))
        .unwrap();
    assert_eq!(next.trackpad_strength.left, 50);
    assert_eq!(next.trackpad_strength.right, 100);
    let err = base
        .merged(&serde_json::json!({ "trackpad_strength": { "right": 250 } }))
        .unwrap_err();
    assert!(err.contains("trackpad_strength"), "{err}");
}

#[test]
fn tick_distance_reads_old_number() {
    let old: Settings =
        serde_json::from_value(json!({ "tuning": { "haptic_tick_distance": 0.2 } })).unwrap();
    assert_eq!(old.tuning.haptic_tick_distance.left, 0.2);
    assert_eq!(old.tuning.haptic_tick_distance.right, 0.2);
    let next = old
        .merged(&json!({ "tuning": { "haptic_tick_distance": { "right": 0.05 } } }))
        .unwrap();
    assert_eq!(next.tuning.haptic_tick_distance.left, 0.2);
    assert_eq!(next.tuning.haptic_tick_distance.right, 0.05);
}

#[test]
fn input_backend_defaults_to_sdl() {
    let s = Settings::default();
    assert_eq!(s.input_backend, InputBackend::Sdl);
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(v["input_backend"], "sdl");
}

#[test]
fn input_backend_accepts_only_known_names() {
    let s = Settings::default()
        .merged(&json!({ "input_backend": "evdev" }))
        .unwrap();
    assert_eq!(s.input_backend, InputBackend::Evdev);
    assert!(
        Settings::default()
            .merged(&json!({ "input_backend": "hidraw" }))
            .is_err()
    );
    let back = s.merged(&json!({ "input_backend": null })).unwrap();
    assert_eq!(back.input_backend, InputBackend::Sdl);
}
