use super::super::*;
use crate::pad::Stick;

fn value(events: &[Event], kind: u16, c: u16) -> i32 {
    events
        .iter()
        .find(|e| e.kind == kind && e.code == c)
        .map(|e| e.value)
        .expect("event present")
}

#[test]
fn buttons_follow_xpad_codes() {
    let pad = PadState::default().with(Button::X).with(Button::Back);
    let events = xbox_frame(&pad);
    assert_eq!(value(&events, code::EV_KEY, code::BTN_X), 1);
    assert_eq!(value(&events, code::EV_KEY, code::BTN_SELECT), 1);
    assert_eq!(value(&events, code::EV_KEY, code::BTN_A), 0);
}

#[test]
fn sticks_flip_y_and_scale() {
    let pad = PadState {
        left_stick: Stick { x: 1.0, y: 1.0 },
        right_stick: Stick { x: -0.5, y: -1.0 },
        left_trigger: 1.0,
        right_trigger: 0.5,
        ..PadState::default()
    };
    let events = xbox_frame(&pad);
    assert_eq!(value(&events, code::EV_ABS, code::ABS_X), STICK_MAX);
    assert_eq!(value(&events, code::EV_ABS, code::ABS_Y), -STICK_MAX);
    assert_eq!(value(&events, code::EV_ABS, code::ABS_RX), -16384);
    assert_eq!(value(&events, code::EV_ABS, code::ABS_RY), STICK_MAX);
    assert_eq!(value(&events, code::EV_ABS, code::ABS_Z), TRIGGER_MAX);
    assert_eq!(value(&events, code::EV_ABS, code::ABS_RZ), 128);
}

#[test]
fn dpad_is_a_hat() {
    let pad = PadState::default()
        .with(Button::DpadUp)
        .with(Button::DpadLeft);
    let events = xbox_frame(&pad);
    assert_eq!(value(&events, code::EV_ABS, code::ABS_HAT0X), -1);
    assert_eq!(value(&events, code::EV_ABS, code::ABS_HAT0Y), -1);
}

#[test]
fn own_pad_is_recognised() {
    assert!(is_virtual(VENDOR, PRODUCT, VERSION));
    // A real Xbox 360 pad.
    assert!(!is_virtual(VENDOR, PRODUCT, 0x0110));
}

#[test]
fn steam_identity_matches_steam() {
    let steam = PadIdentity::Steam(0);
    assert_eq!(steam.name(), "Microsoft X-Box 360 pad 0");
    assert_eq!(steam.ids(), (0x28de, 0x11ff, 1));
    assert_eq!(steam.stick_min(), -32767);
    assert!(is_virtual(0x28de, 0x11ff, 1));
    assert_eq!(PadIdentity::Aurelia.ids(), (VENDOR, PRODUCT, VERSION));
}
