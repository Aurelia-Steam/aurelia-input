use super::super::*;
use crate::kv::parse_root;

const ACTIONS: &str = r##"
"controller_mappings"
{
	"actions"
	{
		"flight"
		{
			"title"		"#FlightSet"
			"legacy_set"		"0"
			"StickPadGyro"
			{
				"steer"
				{
					"title"		"#Steer"
					"input_mode"		"joystick_move"
				}
			}
			"AnalogTrigger"
			{
				"throttle"		"#Throttle"
			}
			"Button"
			{
				"fire"		"#Fire"
				"boost"		"#Boost"
			}
			"Layers"
			{
				"precision_layer"		"#Precision"
			}
		}
		"menu"
		{
			"title"		"Menu"
			"Button"
			{
				"select"		"#Select"
			}
		}
	}
	"action_layers"
	{
		"precision_layer"
		{
			"title"		"#Precision"
			"legacy_set"		"1"
			"set_layer"		"1"
			"parent_set_name"		"flight"
		}
	}
	"localization"
	{
		"english"
		{
			"FlightSet"		"Flight"
			"Fire"		"Fire Cannon"
		}
		"german"
		{
			"fire"		"Kanone"
		}
	}
}
"##;

fn manifest() -> ActionManifest {
    ActionManifest::from_config(&parse_root(ACTIONS).unwrap().1)
}

#[test]
fn sets_and_actions_in_order() {
    let m = manifest();
    assert_eq!(m.sets.len(), 2);
    let flight = m.set("FLIGHT").unwrap();
    assert!(!flight.legacy);
    assert_eq!(
        flight
            .digital
            .iter()
            .map(|d| d.name.as_str())
            .collect::<Vec<_>>(),
        ["fire", "boost"]
    );
    assert_eq!(flight.analog.len(), 2);
    assert_eq!(flight.analog[0].source, AnalogSource::StickPadGyro);
    assert_eq!(
        flight.analog[0].input_mode.as_deref(),
        Some("joystick_move")
    );
    assert_eq!(flight.analog[1].source, AnalogSource::AnalogTrigger);
    assert_eq!(flight.layer_names, ["precision_layer"]);
    assert!(m.has_actions());
}

#[test]
fn layers_know_their_parent() {
    let m = manifest();
    let layer = m.layer("precision_layer").unwrap();
    assert_eq!(layer.parent_set.as_deref(), Some("flight"));
    assert!(layer.actions.legacy);
}

#[test]
fn localization_with_english_fallback() {
    let m = manifest();
    assert_eq!(m.localize("german", "#Fire"), "Kanone");
    assert_eq!(m.localize("german", "#FlightSet"), "Flight");
    assert_eq!(m.localize("english", "#Missing"), "#Missing");
    assert_eq!(m.localize("english", "Plain"), "Plain");
}

#[test]
fn legacy_only_manifest_has_no_actions() {
    let text = r#""controller_mappings" { "actions" { "Preset_1000002" { "title" "Default" "legacy_set" "1" } } }"#;
    let m = ActionManifest::from_config(&parse_root(text).unwrap().1);
    assert!(m.sets[0].legacy);
    assert!(!m.has_actions());
}
