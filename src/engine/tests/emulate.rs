use super::*;
use crate::pad::Button;

const PAD: &str = include_str!("fixtures/pad.vdf");

fn pad_engine() -> Engine {
    Engine::new(ControllerConfig::parse(PAD).unwrap())
}

#[test]
fn config_without_sets_uses_first_preset() {
    let mut e = pad_engine();
    e.update(&PadState::default().with(Button::A));
    assert!(e.output().pad.pressed(Button::B));
    assert!(!e.output().pad.pressed(Button::A));
}

#[test]
fn xinput_trigger_is_full_pull() {
    let mut e = pad_engine();
    e.update(&PadState::default().with(Button::X));
    assert_eq!(e.output().pad.right_trigger, 1.0);
}

#[test]
fn joystick_move_honours_output_side() {
    let mut e = pad_engine();
    let pad = PadState {
        right_stick: Stick { x: 0.0, y: 1.0 },
        ..PadState::default()
    };
    e.update(&pad);
    assert_eq!(e.output().pad.left_stick, Stick { x: 0.0, y: 1.0 });
    assert_eq!(e.output().pad.right_stick, Stick::default());
}

#[test]
fn trigger_output_side_and_none() {
    let mut e = pad_engine();
    let pad = PadState {
        left_trigger: 0.4,
        right_trigger: 0.8,
        ..PadState::default()
    };
    e.update(&pad);
    assert!((e.output().pad.left_trigger - 0.4).abs() < 1e-6);
    // output_trigger 0 drops it.
    assert_eq!(e.output().pad.right_trigger, 0.0);
}

#[test]
fn output_resets_each_frame() {
    let mut e = pad_engine();
    e.update(&PadState::default().with(Button::A));
    e.update(&PadState::default());
    assert_eq!(*e.output(), Output::default());
}

#[test]
fn action_configs_emit_nothing() {
    let mut e = engine();
    e.update(&PadState::default().with(Button::A));
    assert_eq!(*e.output(), Output::default());
}
