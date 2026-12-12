use super::super::*;
use crate::layout::SourceMap;

fn with_settings(source: &str, mode: &str, settings: &[(&str, f64)]) -> Check {
    let map = SourceMap {
        mode: mode.into(),
        settings: settings
            .iter()
            .map(|(k, v)| (k.to_string(), Setting::Number(*v)))
            .collect(),
        ..SourceMap::default()
    };
    check(&Layout {
        name: "t".into(),
        sources: [(source.to_string(), map)].into(),
        ..Layout::default()
    })
}

#[test]
fn camera_modes_fit_sticks_and_pads() {
    for source in [
        "joystick",
        "right_joystick",
        "left_trackpad",
        "right_trackpad",
    ] {
        for mode in ["mouse_joystick", "joystick_camera"] {
            assert_eq!(with_settings(source, mode, &[]), Check::default());
        }
    }
}

#[test]
fn valve_mouse_settings_are_known() {
    let c = with_settings(
        "right_trackpad",
        "absolute_mouse",
        &[
            ("sensitivity", 145.0),
            ("rotation", 15.0),
            ("acceleration", 2.0),
            ("invert_y", 1.0),
            ("sensitivity_vert_scale", 80.0),
        ],
    );
    assert_eq!(c, Check::default());
}

#[test]
fn output_joystick_mouse_only_where_offered() {
    let to_mouse = [("output_joystick", 2.0)];
    assert!(with_settings("joystick", "joystick_move", &to_mouse).is_ok());
    assert!(with_settings("joystick", "joystick_camera", &to_mouse).is_ok());
    assert!(!with_settings("right_trackpad", "mouse_joystick", &to_mouse).is_ok());
}

#[test]
fn defaults_and_choices_in_range() {
    for mode in MODES {
        for s in mode.settings {
            let range = s.min..=s.max;
            if let Some(d) = s.default {
                assert!(range.contains(&d), "{}/{}", mode.id, s.id);
            }
            for (v, _) in s.choices {
                assert!(range.contains(v), "{}/{}", mode.id, s.id);
            }
        }
    }
}
