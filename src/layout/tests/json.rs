use super::super::*;

const SAMPLE: &str = r#"{
  "name": "Heroic menus",
  "sources": {
    "button_diamond": {
      "mode": "four_buttons",
      "inputs": {
        "button_a": [{ "key": "RETURN" }],
        "button_b": [{ "key": "ESCAPE" }, { "on": "long_press", "xinput": "guide" }]
      }
    },
    "right_trackpad": {
      "mode": "absolute_mouse",
      "inputs": { "click": [{ "mouse": "LEFT", "label": "Click" }] },
      "settings": { "sensitivity": 150, "haptic_intensity": 3 }
    }
  }
}"#;

#[test]
fn json_reads_flat_bindings() {
    let layout: Layout = serde_json::from_str(SAMPLE).unwrap();
    let b = &layout.sources["button_diamond"].inputs["button_b"];
    assert_eq!(b[0], Bind::press(Action::Key("ESCAPE".into())));
    assert_eq!(b[1].on, Trigger::LongPress);
    assert_eq!(b[1].action, Action::Xinput("guide".into()));
    let pad = &layout.sources["right_trackpad"];
    assert_eq!(pad.inputs["click"][0].label.as_deref(), Some("Click"));
    assert_eq!(pad.settings["sensitivity"], Setting::Number(150.0));
}

#[test]
fn json_round_trips() {
    let layout: Layout = serde_json::from_str(SAMPLE).unwrap();
    let text = serde_json::to_string(&layout).unwrap();
    assert!(!text.contains("\"on\":\"press\""), "{text}");
    let back: Layout = serde_json::from_str(&text).unwrap();
    assert_eq!(back, layout);
}

#[test]
fn game_action_is_nested() {
    let bind: Bind =
        serde_json::from_str(r#"{"game_action":{"set":"InGame","action":"jump"}}"#).unwrap();
    assert_eq!(
        bind.action,
        Action::GameAction {
            set: "InGame".into(),
            action: "jump".into()
        }
    );
}
