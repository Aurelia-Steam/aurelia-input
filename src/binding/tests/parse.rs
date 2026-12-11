use super::super::*;

fn command(text: &str) -> Command {
    Binding::parse(text).unwrap().command
}

#[test]
fn game_action_with_label() {
    let b = Binding::parse("game_action ship_controls fire_lasers, Fire").unwrap();
    assert_eq!(
        b.command,
        Command::GameAction {
            set: "ship_controls".into(),
            action: "fire_lasers".into()
        }
    );
    assert_eq!(b.label.as_deref(), Some("Fire"));
    assert!(b.command.is_game_action());
    assert!(!b.command.is_emulation());
}

#[test]
fn xinput_is_lowercased() {
    assert_eq!(command("xinput_button A, , "), Command::Xinput("a".into()));
    assert_eq!(
        command("xinput_button TRIGGER_RIGHT"),
        Command::Xinput("trigger_right".into())
    );
}

#[test]
fn label_and_icon_fields() {
    let b = Binding::parse("xinput_button TRIGGER_RIGHT, Quick Aim, icon.png #232323").unwrap();
    assert_eq!(b.label.as_deref(), Some("Quick Aim"));
    assert_eq!(Binding::parse("key_press 1, , ").unwrap().label, None);
}

#[test]
fn keyboard_and_mouse() {
    assert_eq!(
        command("key_press SPACE"),
        Command::KeyPress("SPACE".into())
    );
    assert_eq!(
        command("mouse_button LEFT"),
        Command::MouseButton("LEFT".into())
    );
    assert_eq!(
        command("mouse_wheel SCROLL_UP"),
        Command::MouseWheel("SCROLL_UP".into())
    );
    assert!(command("mouse_wheel SCROLL_UP").is_emulation());
}

#[test]
fn controller_action_keeps_args() {
    assert_eq!(
        command("controller_action CHANGE_PRESET 32766 1 1"),
        Command::ControllerAction(vec![
            "CHANGE_PRESET".into(),
            "32766".into(),
            "1".into(),
            "1".into()
        ])
    );
    assert!(!command("controller_action empty_binding").is_emulation());
}

#[test]
fn unknown_kind_is_kept() {
    assert_eq!(
        command("mode_shift dpad 3"),
        Command::Other {
            kind: "mode_shift".into(),
            args: vec!["dpad".into(), "3".into()]
        }
    );
}

#[test]
fn malformed_bindings_fail() {
    assert!(Binding::parse("").is_err());
    assert!(Binding::parse("game_action only_set").is_err());
    assert!(Binding::parse("xinput_button").is_err());
    assert!(Binding::parse("key_press A B").is_err());
}
