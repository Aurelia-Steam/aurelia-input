use super::super::*;

#[test]
fn names_read_well() {
    assert_eq!(
        describe("controller_neptune_wasd.vdf").unwrap(),
        (
            "Steam Deck".into(),
            "WASD".into(),
            "steam-neptune-wasd".into()
        )
    );
    assert_eq!(
        describe("controller_ps5_gamepad+mouse.vdf").unwrap(),
        (
            "PlayStation 5".into(),
            "Gamepad + Mouse".into(),
            "steam-ps5-gamepad-mouse".into()
        )
    );
    assert_eq!(
        describe("gamepad_fps.vdf").unwrap(),
        (
            "Steam Controller".into(),
            "Gamepad FPS".into(),
            "steam-gamepad-fps".into()
        )
    );
    assert_eq!(
        describe("controller_switch_pro_gamepad_joystick.vdf")
            .unwrap()
            .0,
        "Switch Pro"
    );
    assert!(describe("readme.txt").is_none());
}

#[test]
fn ids_are_valid_layout_ids() {
    for file in ["controller_xbox360_gamepad_fps.vdf", "gamepad+mouse.vdf"] {
        let (_, _, id) = describe(file).unwrap();
        assert!(crate::store::valid_id(&id), "{id}");
    }
}
