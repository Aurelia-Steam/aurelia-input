use super::super::*;

#[test]
fn triton_ids() {
    assert!(PadKind::is_triton(0x28de, 0x1304));
    assert!(!PadKind::is_triton(0x28de, 0x11ff));
    assert!(!PadKind::is_triton(0x045e, 0x028e));
}

#[test]
fn steam_types_and_families() {
    assert_eq!(PadKind::Xbox360.steam_type(), "controller_xbox360");
    assert_eq!(
        PadKind::JoyConLeft.template_families()[0],
        "switch_joycon_left"
    );
    assert_eq!(PadKind::SteamController.template_families()[0], "neptune");
}

#[test]
fn serde_names() {
    let text = serde_json::to_string(&PadKind::JoyConPair).unwrap();
    assert_eq!(text, "\"joy_con_pair\"");
}
