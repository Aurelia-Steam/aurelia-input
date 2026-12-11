use super::*;
use crate::pad::Button;

#[test]
fn button_press_sets_action() {
    let mut e = engine();
    e.update(&PadState::default().with(Button::A));
    assert_eq!(
        digital(&e, "fire"),
        DigitalData {
            state: true,
            active: true
        }
    );
    assert_eq!(
        digital(&e, "boost"),
        DigitalData {
            state: false,
            active: true
        }
    );
    e.update(&PadState::default());
    assert!(!digital(&e, "fire").state);
}

#[test]
fn actions_of_other_sets_are_inactive() {
    let mut e = engine();
    e.update(&PadState::default().with(Button::A));
    assert_eq!(digital(&e, "confirm"), DigitalData::default());
    e.activate_set(set(&e, "Menu"));
    e.update(&PadState::default().with(Button::A));
    assert_eq!(
        digital(&e, "confirm"),
        DigitalData {
            state: true,
            active: true
        }
    );
    assert_eq!(digital(&e, "fire"), DigitalData::default());
}

#[test]
fn shared_action_name_works_in_both_sets() {
    let mut e = engine();
    e.update(&PadState::default().with(Button::Start));
    assert!(digital(&e, "pause").state);
    e.activate_set(set(&e, "Menu"));
    e.update(&PadState::default().with(Button::Start));
    // Menu binds no source to pause.
    assert_eq!(
        digital(&e, "pause"),
        DigitalData {
            state: false,
            active: true
        }
    );
}

#[test]
fn several_sources_feed_one_action() {
    let mut e = engine();
    let stick_click = PadState::default().with(Button::LeftStick);
    e.update(&stick_click);
    assert!(digital(&e, "boost").state);
    let trigger = PadState {
        right_trigger: 1.0,
        ..PadState::default()
    };
    e.update(&trigger);
    assert!(digital(&e, "fire").state);
}

#[test]
fn only_full_press_in_phase_two() {
    let mut e = engine();
    e.update(&PadState::default().with(Button::X));
    assert!(!digital(&e, "boost").state);
}

#[test]
fn layer_overrides_its_sources() {
    let mut e = engine();
    e.activate_layer(set(&e, "Precision"));
    e.update(&PadState::default().with(Button::A).with(Button::Start));
    assert_eq!(
        digital(&e, "fire_precise"),
        DigitalData {
            state: true,
            active: true
        }
    );
    assert_eq!(
        digital(&e, "fire"),
        DigitalData {
            state: false,
            active: true
        }
    );
    // Untouched sources keep the set.
    assert!(digital(&e, "pause").state);
    e.deactivate_all_layers();
    e.update(&PadState::default().with(Button::A));
    assert!(digital(&e, "fire").state);
    assert_eq!(digital(&e, "fire_precise"), DigitalData::default());
}

#[test]
fn stick_as_dpad() {
    let mut e = engine();
    e.activate_set(set(&e, "Menu"));
    let up = PadState {
        right_stick: Stick { x: 0.1, y: 0.8 },
        ..PadState::default()
    };
    e.update(&up);
    assert!(digital(&e, "up").state);
    let slight = PadState {
        right_stick: Stick { x: 0.0, y: 0.3 },
        ..PadState::default()
    };
    e.update(&slight);
    assert!(!digital(&e, "up").state);
}
