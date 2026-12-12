use super::super::*;

fn no_buttons(_: i32) -> bool {
    false
}

#[test]
fn every_button_maps_once() {
    for (code, button) in SDL_BUTTONS {
        let pad = pad_from_raw(|c| c == code, |_| 0);
        assert!(pad.pressed(button), "{button:?}");
        let others = SDL_BUTTONS
            .iter()
            .filter(|(c, _)| *c != code)
            .any(|(_, b)| pad.pressed(*b));
        assert!(!others, "{button:?} leaked");
    }
}

#[test]
fn sdl_layout_is_positional() {
    let south = pad_from_raw(|c| c == 0, |_| 0);
    assert!(south.pressed(Button::A));
    let misc = pad_from_raw(|c| c == 15, |_| 0);
    assert!(misc.pressed(Button::Capture));
}

#[test]
fn y_axis_is_flipped_to_up_positive() {
    let pad = pad_from_raw(no_buttons, |a| match a {
        axis::LEFT_Y => -32768,
        axis::RIGHT_X => 16384,
        axis::RIGHT_Y => 32767,
        _ => 0,
    });
    assert_eq!(pad.left_stick, Stick { x: 0.0, y: 1.0 });
    assert!((pad.right_stick.x - 0.5).abs() < 1e-3);
    assert_eq!(pad.right_stick.y, -1.0);
}

#[test]
fn triggers_are_zero_to_one() {
    let pad = pad_from_raw(no_buttons, |a| match a {
        axis::LEFT_TRIGGER => 32767,
        axis::RIGHT_TRIGGER => -5,
        _ => 0,
    });
    assert_eq!(pad.left_trigger, 1.0);
    assert_eq!(pad.right_trigger, 0.0);
}

#[test]
fn touch_is_centred_and_up_positive() {
    let centre = touch_from_sdl(true, 0.5, 0.5);
    assert_eq!((centre.x, centre.y), (0.0, 0.0));
    let top_left = touch_from_sdl(true, 0.0, 0.0);
    assert_eq!((top_left.x, top_left.y), (-1.0, 1.0));
    assert!(!touch_from_sdl(false, 0.2, 0.2).touched);
}

#[test]
fn steam_controller_layout_matches_hardware() {
    // Codes confirmed on real hardware.
    let cases = [
        (4, Button::Back),
        (5, Button::Guide),
        (6, Button::Start),
        (15, Button::Capture),
        (16, Button::RightPaddle1),
        (17, Button::LeftPaddle1),
        (18, Button::RightPaddle2),
        (19, Button::LeftPaddle2),
        (20, Button::LeftPadClick),
        (21, Button::RightPadClick),
        (22, Button::LeftStickTouch),
        (23, Button::RightStickTouch),
        (24, Button::LeftHandTouch),
        (25, Button::RightHandTouch),
    ];
    for (code, button) in cases {
        assert!(pad_from_raw(|c| c == code, |_| 0).pressed(button), "{code}");
    }
}

#[test]
fn pulse_report_layout() {
    use crate::engine::PadSide;
    let report = pulse_report(PadSide::Right, 0x0102, 0, 1);
    assert_eq!(report, [0x81, 2, 0x02, 0x01, 0, 0, 1, 0]);
    assert_eq!(pulse_report(PadSide::Left, 1, 0, 1)[1], 1);
    assert_eq!(pulse_micros(0), 0);
    assert!(pulse_micros(3) > pulse_micros(1));
    assert_eq!(pulse_micros(4), CLICK_PULSE_MICROS);
}

#[test]
fn sweep_report_layout() {
    use crate::engine::PadSide;
    let sweep = Sweep {
        side: PadSide::Left,
        gain_db: -6,
        duration_ms: 0x0102,
        start_hz: 400,
        end_hz: 1200,
    };
    let r = sweep_report(sweep);
    assert_eq!(r[..5], [0x84, 1, 0xfa, 0x02, 0x01]);
    assert_eq!(u16::from_le_bytes([r[5], r[6]]), 400);
    assert_eq!(u16::from_le_bytes([r[7], r[8]]), 1200);
}

#[test]
fn tone_report_layout() {
    let tone = Tone {
        gain_db: 0,
        hz: 1960,
        duration_ms: 135,
        lfo_hz: 0,
        lfo_depth: 0,
    };
    let r = tone_report(tone);
    assert_eq!(r[..3], [0x83, BOTH_PADS, 0]);
    assert_eq!(u16::from_le_bytes([r[3], r[4]]), 1960);
    assert_eq!(u16::from_le_bytes([r[5], r[6]]), 135);
    assert_eq!(r[7..], [0, 0, 0]);
}

#[test]
fn chimes_move_one_semitone() {
    let semitone = 2f32.powf(1.0 / 12.0);
    let up = f32::from(CHIME_UP_HZ) / f32::from(CHIME_HZ);
    let down = f32::from(CHIME_HZ) / f32::from(CHIME_DOWN_HZ);
    assert!((up - semitone).abs() < 0.001, "{up}");
    assert!((down - semitone).abs() < 0.001, "{down}");
    let r = chime_report(CHIME_UP_HZ);
    assert_eq!(r[..2], [0x84, BOTH_PADS]);
    assert_eq!(u16::from_le_bytes([r[7], r[8]]), CHIME_UP_HZ);
}
