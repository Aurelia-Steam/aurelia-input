use super::*;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn stick_inside_deadzone_is_zero() {
    let mut e = engine();
    let pad = PadState {
        left_stick: Stick { x: 0.15, y: 0.0 },
        ..PadState::default()
    };
    e.update(&pad);
    let steer = analog(&e, "steer");
    assert!(steer.active);
    assert_eq!(steer.mode, SourceMode::JoystickMove);
    assert_eq!((steer.x, steer.y), (0.0, 0.0));
}

#[test]
fn stick_is_rescaled_past_deadzone() {
    let mut e = engine();
    let pad = PadState {
        left_stick: Stick { x: 0.0, y: -0.6 },
        ..PadState::default()
    };
    e.update(&pad);
    let steer = analog(&e, "steer");
    // inner 6553/32767 ≈ 0.2
    let inner = 6553.0 / 32767.0;
    assert!(close(steer.y, -(0.6 - inner) / (1.0 - inner)));
    assert!(close(steer.x, 0.0));
}

#[test]
fn full_deflection_stays_on_unit_circle() {
    let mut e = engine();
    let pad = PadState {
        left_stick: Stick { x: 1.0, y: 1.0 },
        ..PadState::default()
    };
    e.update(&pad);
    let steer = analog(&e, "steer");
    assert!(close(steer.x.hypot(steer.y), 1.0));
}

#[test]
fn trigger_feeds_x() {
    let mut e = engine();
    let pad = PadState {
        right_trigger: 0.4,
        ..PadState::default()
    };
    e.update(&pad);
    let throttle = analog(&e, "throttle");
    assert_eq!(throttle.mode, SourceMode::Trigger);
    assert!(close(throttle.x, 0.4));
    assert!(!digital(&e, "fire").state);
}

#[test]
fn other_set_analog_is_inactive() {
    let mut e = engine();
    e.update(&PadState::default());
    assert_eq!(analog(&e, "cursor"), AnalogData::default());
}

#[test]
fn strongest_source_wins() {
    let mut e = engine();
    e.activate_set(set(&e, "Menu"));
    // Stick small, dpad full right.
    let pad = PadState {
        left_stick: Stick { x: 0.0, y: 0.3 },
        ..PadState::default()
    }
    .with(crate::pad::Button::DpadRight);
    e.update(&pad);
    let cursor = analog(&e, "cursor");
    assert_eq!((cursor.x, cursor.y), (1.0, 0.0));
    let only_stick = PadState {
        left_stick: Stick { x: 0.0, y: 0.3 },
        ..PadState::default()
    };
    e.update(&only_stick);
    assert!(close(analog(&e, "cursor").y, 0.3));
}

#[test]
fn values_reset_each_frame() {
    let mut e = engine();
    let pad = PadState {
        right_trigger: 0.7,
        ..PadState::default()
    };
    e.update(&pad);
    e.update(&PadState::default());
    assert_eq!(analog(&e, "throttle").x, 0.0);
    assert!(analog(&e, "throttle").active);
}
