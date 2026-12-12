use super::super::*;

#[test]
fn press_and_release() {
    let mut pad = PadState::default().with(Button::A).with(Button::Capture);
    assert!(pad.pressed(Button::A));
    assert!(pad.pressed(Button::Capture));
    assert!(!pad.pressed(Button::B));
    pad.set(Button::A, false);
    assert!(!pad.pressed(Button::A));
    assert!(pad.pressed(Button::Capture));
}

#[test]
fn all_lists_every_bit_once() {
    for (i, b) in Button::ALL.iter().enumerate() {
        assert_eq!(*b as usize, i);
    }
    let pad = PadState::default()
        .with(Button::RightHandTouch)
        .with(Button::A);
    assert_eq!(pad.held(), [Button::A, Button::RightHandTouch]);
}
