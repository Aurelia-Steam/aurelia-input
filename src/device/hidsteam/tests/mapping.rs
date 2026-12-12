use super::super::*;
use crate::device::{SDL_BUTTONS, pad_from_raw};

fn no_keys(_: u16) -> bool {
    false
}

fn axes(values: &[(u16, i32)]) -> impl Fn(u16) -> i32 + '_ {
    move |c| {
        values
            .iter()
            .find(|(code, _)| *code == c)
            .map_or(0, |(_, v)| *v)
    }
}

#[test]
fn every_key_maps_to_one_button() {
    for (key, button) in BUTTONS {
        let pad = pad_from_evdev(|c| c == key, |_| 0);
        assert_eq!(pad.held(), vec![button], "{key:#x}");
    }
}

#[test]
fn buttons_match_sdl_backend() {
    // Same raw bit, same Button.
    let pairs = [
        (code::BTN_A, 0),
        (code::BTN_B, 1),
        (code::BTN_X, 2),
        (code::BTN_Y, 3),
        (code::BTN_SELECT, 4),
        (code::BTN_MODE, 5),
        (code::BTN_START, 6),
        (code::BTN_THUMBL, 7),
        (code::BTN_THUMBR, 8),
        (code::BTN_TL, 9),
        (code::BTN_TR, 10),
        (code::BTN_DPAD_UP, 11),
        (code::BTN_DPAD_DOWN, 12),
        (code::BTN_DPAD_LEFT, 13),
        (code::BTN_DPAD_RIGHT, 14),
        (code::BTN_BASE, 15),
        (code::BTN_GRIPR, 16),
        (code::BTN_GRIPL, 17),
        (code::BTN_GRIPR2, 18),
        (code::BTN_GRIPL2, 19),
        (code::BTN_THUMB, 20),
        (code::BTN_THUMB2, 21),
    ];
    assert_eq!(pairs.len(), BUTTONS.len());
    for (key, sdl) in pairs {
        let ours = pad_from_evdev(|c| c == key, |_| 0);
        let theirs = pad_from_raw(|c| c == sdl, |_| 0);
        assert_eq!(ours.held(), theirs.held(), "{key:#x} vs SDL {sdl}");
    }
    // Touch sensors have no evdev code.
    assert!(SDL_BUTTONS.iter().any(|&(c, _)| c == 22));
}

#[test]
fn full_pull_keys_are_ignored() {
    let pad = pad_from_evdev(|c| c == code::BTN_TL2 || c == code::BTN_TR2, |_| 0);
    assert!(pad.held().is_empty());
}

#[test]
fn sticks_are_up_positive() {
    // hid-steam negates raw Y.
    let pad = pad_from_evdev(
        no_keys,
        axes(&[
            (code::ABS_X, 32767),
            (code::ABS_Y, -32767),
            (code::ABS_RX, -16384),
            (code::ABS_RY, 32767),
        ]),
    );
    assert_eq!(pad.left_stick, Stick { x: 1.0, y: 1.0 });
    assert!((pad.right_stick.x + 0.5).abs() < 1e-3);
    assert_eq!(pad.right_stick.y, -1.0);
}

#[test]
fn sticks_match_sdl_backend() {
    // Both report Y as -raw.
    let raw_y = 12000;
    let ours = pad_from_evdev(no_keys, axes(&[(code::ABS_Y, -raw_y)]));
    let theirs = pad_from_raw(|_| false, |a| if a == 1 { -raw_y as i16 } else { 0 });
    assert!((ours.left_stick.y - theirs.left_stick.y).abs() < 1e-6);
    assert!(ours.left_stick.y > 0.0);
}

#[test]
fn triggers_are_zero_to_one() {
    let pad = pad_from_evdev(
        no_keys,
        axes(&[(code::ABS_HAT2Y, 32767), (code::ABS_HAT2X, -40)]),
    );
    assert_eq!(pad.left_trigger, 1.0);
    assert_eq!(pad.right_trigger, 0.0);
    let half = pad_from_evdev(no_keys, axes(&[(code::ABS_HAT2X, 16384)]));
    assert!((half.right_trigger - 0.5).abs() < 1e-3);
}

#[test]
fn trackpads_touch_and_position() {
    let pad = pad_from_evdev(
        no_keys,
        axes(&[
            (code::ABS_HAT0X, -32767),
            (code::ABS_HAT0Y, 32767),
            (code::ABS_HAT1X, 8000),
        ]),
    );
    assert!(pad.left_pad.touched);
    assert_eq!((pad.left_pad.x, pad.left_pad.y), (-1.0, 1.0));
    assert!(pad.right_pad.touched);
    assert_eq!(pad.right_pad.y, 0.0);
    let lifted = pad_from_evdev(no_keys, |_| 0);
    assert!(!lifted.left_pad.touched && !lifted.right_pad.touched);
}

#[test]
fn trackpads_match_sdl_touch() {
    // SDL scales raw by 1/65536.
    let (rx, ry) = (20000, -10000);
    let sdl = crate::device::touch_from_sdl(
        true,
        rx as f32 / 65536.0 + 0.5,
        -(ry as f32) / 65536.0 + 0.5,
    );
    let pad = pad_from_evdev(
        no_keys,
        axes(&[(code::ABS_HAT1X, rx), (code::ABS_HAT1Y, ry)]),
    );
    assert!((pad.right_pad.x - sdl.x).abs() < 1e-3);
    assert!((pad.right_pad.y - sdl.y).abs() < 1e-3);
}

#[test]
fn motion_uses_sdl_units_and_axes() {
    let m = motion_from_evdev(axes(&[
        (code::ABS_RX, 16384),
        (code::ABS_RY, -32768),
        (code::ABS_RZ, 0),
        (code::ABS_X, 0),
        (code::ABS_Y, 16384),
        (code::ABS_Z, -8192),
    ]));
    // 1000 °/s and -2000 °/s.
    assert!((m.gyro[0] - 1000f32.to_radians()).abs() < 1e-3);
    assert!((m.gyro[1] + 2000f32.to_radians()).abs() < 1e-3);
    assert_eq!(m.gyro[2], 0.0);
    // Y is 1g, Z -0.5g.
    assert!((m.accel[1] - 9.80665).abs() < 1e-4);
    assert!((m.accel[2] + 4.903325).abs() < 1e-4);
}

#[test]
fn rumble_levels_and_length() {
    assert_eq!(rumble_levels(1.0, 0.0), (u16::MAX, 0));
    assert_eq!(rumble_levels(-1.0, 2.0), (0, u16::MAX));
    assert_eq!(rumble_levels(0.5, 0.25), (32767, 16383));
    assert_eq!(ff_length(300), 300);
    assert_eq!(ff_length(0), 0);
    assert_eq!(ff_length(100_000), u16::MAX);
}
