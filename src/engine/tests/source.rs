use super::super::source::*;
use crate::config::Group;
use crate::pad::{Button, PadState, Stick};

#[test]
fn diamond_and_dpad_directions() {
    let pad = PadState::default().with(Button::Y).with(Button::DpadLeft);
    assert!(pressed(&pad, "button_diamond", "button_y"));
    assert!(pressed(&pad, "button_diamond", "dpad_north"));
    assert!(!pressed(&pad, "button_diamond", "button_a"));
    assert!(pressed(&pad, "dpad", "dpad_west"));
    // four_buttons on the dpad source.
    assert!(pressed(&pad, "dpad", "button_x"));
}

#[test]
fn stick_directions_use_threshold() {
    let pad = PadState {
        left_stick: Stick {
            x: -STICK_DIRECTION,
            y: 0.2,
        },
        ..PadState::default()
    };
    assert!(pressed(&pad, "joystick", "dpad_west"));
    assert!(!pressed(&pad, "joystick", "dpad_north"));
    assert!(!pressed(&pad, "right_joystick", "dpad_west"));
}

#[test]
fn clicks_and_switches() {
    let pad = PadState {
        left_trigger: TRIGGER_CLICK,
        right_trigger: 0.5,
        ..PadState::default()
    }
    .with(Button::RightStick)
    .with(Button::Back)
    .with(Button::RightPaddle2);
    assert!(pressed(&pad, "left_trigger", "click"));
    assert!(!pressed(&pad, "right_trigger", "click"));
    assert!(pressed(&pad, "right_joystick", "click"));
    assert!(!pressed(&pad, "joystick", "click"));
    assert!(pressed(&pad, "switch", "button_menu"));
    assert!(pressed(&pad, "switch", "button_back_right_upper"));
    assert!(!pressed(&pad, "switch", "button_escape"));
    assert!(!pressed(&pad, "switch", "unknown"));
}

#[test]
fn analog_per_source() {
    let group = Group::default();
    let pad = PadState {
        right_stick: Stick { x: 0.3, y: -0.4 },
        left_trigger: 0.25,
        ..PadState::default()
    }
    .with(Button::DpadUp)
    .with(Button::DpadLeft);
    assert_eq!(analog(&pad, "right_joystick", &group), Some((0.3, -0.4)));
    assert_eq!(analog(&pad, "left_trigger", &group), Some((0.25, 0.0)));
    assert_eq!(analog(&pad, "dpad", &group), Some((-1.0, 1.0)));
    assert_eq!(analog(&pad, "switch", &group), None);
}
