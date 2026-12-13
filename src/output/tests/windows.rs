use super::super::*;
use crate::pad::Stick;

#[test]
fn every_steam_key_reaches_windows() {
    for &(name, linux) in keys::KEYS.iter() {
        assert!(win_key(linux).is_some(), "{name} ({linux}) unmapped");
    }
}

#[test]
fn letters_are_set1_scancodes() {
    assert_eq!(
        win_key(keys::key_code("A").unwrap()),
        Some(WinKey::Scan(0x1e, false))
    );
    assert_eq!(
        win_key(keys::key_code("ESCAPE").unwrap()),
        Some(WinKey::Scan(0x01, false))
    );
}

#[test]
fn navigation_keys_are_extended() {
    let up = keys::key_code("UP_ARROW").unwrap();
    assert_eq!(win_key(up), Some(WinKey::Scan(0x48, true)));
    let kp8 = keys::key_code("KEYPAD_8").unwrap();
    assert_eq!(win_key(kp8), Some(WinKey::Scan(0x48, false)));
}

#[test]
fn function_keys_past_f12_use_vks() {
    assert_eq!(
        win_key(keys::key_code("F13").unwrap()),
        Some(WinKey::Vk(0x7c, false))
    );
    assert_eq!(
        win_key(keys::key_code("F24").unwrap()),
        Some(WinKey::Vk(0x87, false))
    );
}

#[test]
fn xinput_report_keeps_y_up() {
    let mut pad = PadState::default().with(Button::A).with(Button::DpadLeft);
    pad.left_stick = Stick { x: 1.0, y: 1.0 };
    pad.right_stick = Stick { x: -1.0, y: -0.5 };
    pad.right_trigger = 1.0;
    let r = xinput_report(&pad);
    assert_eq!(r.buttons.raw, 0x1000 | 0x0004);
    assert_eq!((r.thumb_lx, r.thumb_ly), (32767, 32767));
    assert_eq!((r.thumb_rx, r.thumb_ry), (-32767, -16384));
    assert_eq!((r.left_trigger, r.right_trigger), (0, 255));
}

#[test]
fn xinput_rumble_plays_until_stopped() {
    let r = rumble_from_xinput(255, 0);
    assert_eq!((r.low, r.high, r.ms), (1.0, 0.0, u32::MAX));
    assert_eq!(rumble_from_xinput(0, 0), Rumble::STOP);
}

#[test]
fn desktop_events_become_inputs() {
    let key = |c, value| Event {
        kind: code::EV_KEY,
        code: c,
        value,
    };
    let rel = |c, value| Event {
        kind: code::EV_REL,
        code: c,
        value,
    };
    let events = [
        key(30, 1),
        key(0x110, 1),
        rel(code::REL_X, 3),
        rel(code::REL_Y, -2),
        rel(code::REL_WHEEL, 1),
    ];
    // Key, click, wheel, one move.
    assert_eq!(inputs(&events).len(), 4);
}

#[test]
fn viiper_frame_matches_its_wire_format() {
    let mut pad = PadState::default().with(Button::A).with(Button::DpadLeft);
    pad.left_trigger = 0.5;
    pad.right_trigger = 1.0;
    pad.left_stick = Stick { x: 1.0, y: -1.0 };
    pad.right_stick = Stick { x: 0.0, y: 0.5 };
    let f = viiper_report(&pad);
    // u32 buttons, u8 LT, u8 RT, i16 x4, 6 reserved.
    assert_eq!(&f[0..4], &0x1004u32.to_le_bytes());
    assert_eq!((f[4], f[5]), (128, 255));
    assert_eq!(&f[6..8], &32767i16.to_le_bytes());
    assert_eq!(&f[8..10], &(-32767i16).to_le_bytes());
    assert_eq!(&f[10..12], &0i16.to_le_bytes());
    assert_eq!(&f[12..14], &16384i16.to_le_bytes());
    assert_eq!(&f[14..], &[0; 6]);
}
