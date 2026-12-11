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
