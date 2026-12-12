use super::super::keys::*;

#[test]
fn common_steam_names_map() {
    assert_eq!(key_code("A"), Some(30));
    assert_eq!(key_code("ESCAPE"), Some(1));
    assert_eq!(key_code("LEFT_SHIFT"), Some(42));
    assert_eq!(key_code("BACK_TICK"), Some(41));
    assert_eq!(key_code("unknown_key"), None);
}

#[test]
fn mouse_buttons_map() {
    assert_eq!(mouse_code("LEFT"), Some(0x110));
    assert_eq!(mouse_code("forward"), Some(0x114));
}

#[test]
fn names_are_unique() {
    for (i, (name, _)) in KEYS.iter().enumerate() {
        assert!(!KEYS[..i].iter().any(|(n, _)| n == name), "{name}");
    }
}
