use super::*;

#[test]
fn sets_then_layers_from_one() {
    let e = engine();
    assert_eq!(e.action_set_handle("Flight"), Some(SetHandle(1)));
    assert_eq!(e.action_set_handle("menu"), Some(SetHandle(2)));
    assert_eq!(e.action_set_handle("Precision"), Some(SetHandle(3)));
    assert_eq!(e.action_set_handle("Nope"), None);
}

#[test]
fn action_handles_are_global_by_name() {
    let e = engine();
    let pause = e.digital_action_handle("pause").unwrap();
    assert_eq!(e.digital_action_handle("PAUSE"), Some(pause));
    assert_eq!(e.digital_action_handle("fire"), Some(DigitalHandle(1)));
    assert!(e.digital_action_handle("fire_precise").is_some());
    assert_eq!(e.analog_action_handle("steer"), Some(AnalogHandle(1)));
    assert_eq!(e.analog_action_handle("cursor"), Some(AnalogHandle(3)));
    assert_eq!(e.analog_action_handle("fire"), None);
}

#[test]
fn unknown_handles_read_as_inactive() {
    let e = engine();
    assert_eq!(e.digital(DigitalHandle(0)), DigitalData::default());
    assert_eq!(e.digital(DigitalHandle(99)), DigitalData::default());
    assert_eq!(e.analog(AnalogHandle(0)), AnalogData::default());
}

#[test]
fn source_mode_numbers_match_sdk() {
    assert_eq!(SourceMode::None as i32, 0);
    assert_eq!(SourceMode::JoystickMove as i32, 6);
    assert_eq!(SourceMode::Trigger as i32, 10);
    assert_eq!(SourceMode::Switches as i32, 16);
    assert_eq!(
        SourceMode::from_mode("four_buttons"),
        SourceMode::FourButtons
    );
    assert_eq!(SourceMode::from_mode("bogus"), SourceMode::None);
}
