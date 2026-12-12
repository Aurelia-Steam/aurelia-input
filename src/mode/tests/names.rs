use super::super::*;

#[test]
fn modes_have_distinct_names_and_icons() {
    let [a, b] = Mode::ALL;
    assert_ne!(a.label(), b.label());
    assert_ne!(a.icon_name(), b.icon_name());
    assert_eq!(Mode::Gamepad.toggled(), Mode::Desktop);
}

#[test]
fn set_mode_overrides_switch() {
    let mut switch = ModeSwitch::new(Mode::Gamepad);
    switch.set_mode(Mode::Desktop);
    assert_eq!(switch.mode(), Mode::Desktop);
}
