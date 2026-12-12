use super::super::source::*;
use crate::config::Group;
use crate::pad::{Button, PadState, Stick, Touch};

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
    .with(Button::RightPaddle1);
    assert!(pressed(&pad, "left_trigger", "click"));
    assert!(!pressed(&pad, "right_trigger", "click"));
    assert!(pressed(&pad, "right_joystick", "click"));
    assert!(!pressed(&pad, "joystick", "click"));
    assert!(pressed(&pad, "switch", "button_menu"));
    assert!(pressed(&pad, "switch", "button_back_right_upper"));
    assert!(!pressed(&pad, "switch", "button_back_right"));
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

#[test]
fn trackpad_dpad_needs_click() {
    let touch = Touch {
        touched: true,
        x: 0.0,
        y: 0.9,
    };
    let pad = PadState {
        right_pad: touch,
        ..PadState::default()
    };
    assert!(!pressed(&pad, "right_trackpad", "dpad_north"));
    let clicked = pad.with(Button::RightPadClick);
    assert!(pressed(&clicked, "right_trackpad", "dpad_north"));
    assert!(pressed(&clicked, "right_trackpad", "click"));
}

#[test]
fn trackpad_position_only_while_touched() {
    let mut pad = PadState {
        left_pad: Touch {
            touched: false,
            x: 0.5,
            y: 0.5,
        },
        ..PadState::default()
    };
    let group = Group::default();
    assert_eq!(analog(&pad, "left_trackpad", &group), Some((0.0, 0.0)));
    pad.left_pad.touched = true;
    let (x, y) = analog(&pad, "left_trackpad", &group).unwrap();
    assert!((x - 0.5).abs() < 1e-6 && (y - 0.5).abs() < 1e-6);
}

fn with_settings(pairs: &[(&str, &str)]) -> Group {
    Group {
        settings: pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        ..Group::default()
    }
}

#[test]
fn trackpad_dpad_without_click_needs_touch() {
    let group = with_settings(&[("requires_click", "0")]);
    let mut pad = PadState {
        right_pad: Touch {
            touched: true,
            x: 0.0,
            y: 0.9,
        },
        ..PadState::default()
    };
    assert!(pressed_in(&pad, "right_trackpad", "dpad_north", &group));
    pad.right_pad.touched = false;
    assert!(!pressed_in(&pad, "right_trackpad", "dpad_north", &group));
}

#[test]
fn dpad_deadzone_sets_threshold() {
    let pad = PadState {
        left_stick: Stick { x: 0.3, y: 0.0 },
        ..PadState::default()
    };
    assert!(!pressed(&pad, "joystick", "dpad_east"));
    let low = with_settings(&[("deadzone", "6000")]);
    assert!(pressed_in(&pad, "joystick", "dpad_east", &low));
}

#[test]
fn overlap_off_keeps_dominant_axis() {
    let pad = PadState {
        left_stick: Stick { x: 0.8, y: 0.6 },
        ..PadState::default()
    };
    assert!(pressed(&pad, "joystick", "dpad_north"));
    for off in ["0", "false"] {
        let group = with_settings(&[("overlap", off)]);
        assert!(pressed_in(&pad, "joystick", "dpad_east", &group));
        assert!(!pressed_in(&pad, "joystick", "dpad_north", &group));
    }
}
