use super::super::*;

#[test]
fn writes_steam_tab_style() {
    let mut inner = Obj::default();
    inner.push_str("autosave", "1");
    let mut root = Obj::default();
    root.push_obj("1942280", inner);
    let text = write("controller_config", &root);
    assert_eq!(
        text,
        "\"controller_config\"\n{\n\t\"1942280\"\n\t{\n\t\t\"autosave\"\t\t\"1\"\n\t}\n}\n"
    );
}

#[test]
fn round_trips_escapes() {
    let mut root = Obj::default();
    root.push_str("q", "a \"b\" C:\\x");
    let (_, back) = parse_root(&write("r", &root)).unwrap();
    assert_eq!(back, root);
}
