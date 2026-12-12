use super::super::*;
use crate::layout::{Bind, SourceMap};

fn layout(source: &str, map: SourceMap) -> Layout {
    Layout {
        name: "t".into(),
        sources: [(source.to_string(), map)].into(),
        ..Layout::default()
    }
}

fn map(mode: &str, input: &str, action: Action) -> SourceMap {
    SourceMap {
        mode: mode.into(),
        inputs: [(input.to_string(), vec![Bind::press(action)])].into(),
        ..SourceMap::default()
    }
}

#[test]
fn every_source_mode_exists() {
    for s in SOURCES {
        for m in s.modes {
            assert!(mode(m).is_some(), "{} lists {m}", s.id);
        }
    }
}

#[test]
fn valid_layout_passes() {
    let l = layout(
        "button_diamond",
        map("four_buttons", "button_a", Action::Key("return".into())),
    );
    assert_eq!(check(&l), Check::default());
}

#[test]
fn click_is_extra_input_on_sticks() {
    let l = layout(
        "joystick",
        map("joystick_mouse", "click", Action::Mouse("LEFT".into())),
    );
    assert!(check(&l).is_ok());
}

#[test]
fn wrong_names_are_errors() {
    let bad_source = layout("nose", map("dpad", "dpad_north", Action::Key("A".into())));
    assert!(!check(&bad_source).is_ok());
    let bad_mode = layout(
        "left_trigger",
        map("scrollwheel", "click", Action::Key("A".into())),
    );
    assert!(!check(&bad_mode).is_ok());
    let bad_input = layout("dpad", map("dpad", "button_a", Action::Key("A".into())));
    assert!(!check(&bad_input).is_ok());
    let bad_key = layout(
        "dpad",
        map("dpad", "dpad_north", Action::Key("NOPE".into())),
    );
    assert!(!check(&bad_key).is_ok());
}

#[test]
fn unsupported_trigger_only_warns() {
    let mut m = map("dpad", "dpad_north", Action::Key("A".into()));
    m.inputs.get_mut("dpad_north").unwrap()[0].on = Trigger::LongPress;
    let c = check(&layout("dpad", m));
    assert!(c.is_ok());
    assert_eq!(c.warnings.len(), 1);
}

#[test]
fn setting_range_is_checked() {
    let mut m = map("absolute_mouse", "click", Action::Mouse("LEFT".into()));
    m.settings
        .insert("haptic_intensity".into(), Setting::Number(9.0));
    assert!(!check(&layout("right_trackpad", m)).is_ok());
}

#[test]
fn schema_serializes() {
    let json = serde_json::to_value(schema()).unwrap();
    assert_eq!(json["version"], SCHEMA_VERSION);
    assert!(json["outputs"]["key"].as_array().unwrap().len() > 100);
    assert_eq!(json["triggers"][0]["id"], "press");
}

#[test]
fn probes_name_each_press_once() {
    let probes = input_probes();
    for &(source, input) in &probes {
        if let Some(alias) = input_alias(source, input) {
            assert!(
                !probes.contains(&(source, alias)),
                "{source}: {input} and {alias}"
            );
        }
    }
    assert!(probes.contains(&("button_diamond", "button_a")));
    assert!(probes.contains(&("joystick", "dpad_west")));
    assert!(probes.contains(&("switch", "button_escape")));
    assert!(probes.contains(&("left_trigger", "click")));
}

#[test]
fn aliases_pair_both_ways() {
    assert_eq!(input_alias("dpad", "dpad_north"), Some("button_y"));
    assert_eq!(input_alias("joystick", "button_y"), Some("dpad_north"));
    assert_eq!(input_alias("joystick", "click"), None);
    assert_eq!(input_alias("right_trigger", "edge"), Some("click"));
}
