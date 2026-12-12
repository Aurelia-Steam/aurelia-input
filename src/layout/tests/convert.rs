use super::super::*;
use crate::pad::{Button, PadState, Touch};
use crate::{ControllerConfig, Engine};

const DESKTOP: &str = include_str!("../../engine/tests/fixtures/desktop.vdf");

fn imported() -> Imported {
    Layout::from_config(&ControllerConfig::parse(DESKTOP).unwrap(), None).unwrap()
}

#[test]
fn import_keeps_sources_modes_and_bindings() {
    let Imported { layout, warnings } = imported();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(layout.name, "Desktop");
    let diamond = &layout.sources["button_diamond"];
    assert_eq!(diamond.mode, "four_buttons");
    assert_eq!(
        diamond.inputs["button_a"],
        [Bind {
            on: Trigger::Press,
            action: Action::Key("SPACE".into()),
            label: None,
        }]
    );
    let mouse = &layout.sources["right_trackpad"];
    assert_eq!(mouse.settings["sensitivity"], Setting::Number(200.0));
}

#[test]
fn converted_layout_drives_engine_the_same() {
    let original = ControllerConfig::parse(DESKTOP).unwrap();
    let mut a = Engine::new(original);
    let mut b = Engine::new(imported().layout.to_config());
    let frames = [
        PadState::default().with(Button::A),
        PadState {
            right_pad: Touch {
                touched: true,
                x: 0.1,
                y: 0.0,
            },
            ..PadState::default()
        },
        PadState {
            right_pad: Touch {
                touched: true,
                x: 0.3,
                y: 0.2,
            },
            ..PadState::default()
        }
        .with(Button::RightPadClick),
        PadState::default(),
    ];
    for pad in &frames {
        a.update(pad);
        b.update(pad);
        assert_eq!(a.output(), b.output());
    }
}

#[test]
fn to_config_groups_triggers_per_input() {
    let mut layout = Layout {
        name: "t".into(),
        ..Layout::default()
    };
    layout.sources.insert(
        "switch".into(),
        SourceMap {
            mode: "switches".into(),
            inputs: [(
                "button_escape".into(),
                vec![
                    Bind::press(Action::Key("ESCAPE".into())),
                    Bind::press(Action::Key("TAB".into())),
                    Bind {
                        on: Trigger::LongPress,
                        action: Action::Xinput("guide".into()),
                        label: None,
                    },
                ],
            )]
            .into(),
            settings: BTreeMap::new(),
        },
    );
    let config = layout.to_config();
    let input = &config.groups[0].inputs[0];
    assert_eq!(input.activators.len(), 2);
    assert_eq!(input.activators[0].bindings.len(), 2);
    assert_eq!(config.presets[0].sources[0].source, "switch");
}

#[test]
fn import_warns_on_unknown_set() {
    let config = ControllerConfig::parse(DESKTOP).unwrap();
    assert!(Layout::from_config(&config, Some("Nope")).is_err());
}

#[test]
fn settings_print_like_steam() {
    assert_eq!(Setting::Number(2.0).to_steam(), "2");
    assert_eq!(Setting::Number(1.5).to_steam(), "1.5");
    assert_eq!(Setting::parse("abc"), Setting::Text("abc".into()));
}
