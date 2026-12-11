use super::super::*;

const SET: &str = r#""controller_config"
{
	"252490"
	{
		"workshop"		"581070675"
	}
	"413080"
	{
		"autosave"		"1"
	}
	"275850"
	{
		"template"		"GAME_controller_neptune.vdf"
	}
	"steam_app_shortcut"
	{
		"mystery"		"x"
	}
	"empty"
	{
	}
}
"#;

#[test]
fn reads_every_selection_kind() {
    let set = ConfigSet::parse(SET).unwrap();
    assert_eq!(set.entries.len(), 4);
    assert_eq!(set.get("252490"), Some(&Selection::Workshop(581070675)));
    assert_eq!(set.get("413080"), Some(&Selection::Autosave));
    assert_eq!(
        set.get("275850"),
        Some(&Selection::Template("GAME_controller_neptune.vdf".into()))
    );
    assert_eq!(
        set.get("steam_app_shortcut"),
        Some(&Selection::Other {
            key: "mystery".into(),
            value: "x".into()
        })
    );
    assert_eq!(set.get("empty"), None);
}

#[test]
fn empty_file() {
    let set = ConfigSet::parse("\"controller_config\"\n{\n}\n").unwrap();
    assert!(set.entries.is_empty());
    assert_eq!(set.to_vdf(), "\"controller_config\"\n{\n}\n");
}

#[test]
fn set_replaces_or_appends() {
    let mut set = ConfigSet::parse(SET).unwrap();
    set.set("413080", Selection::Workshop(7));
    set.set("1942280", Selection::Autosave);
    assert_eq!(set.get("413080"), Some(&Selection::Workshop(7)));
    assert_eq!(set.entries.last().unwrap().0, "1942280");
    assert_eq!(set.remove("1942280"), Some(Selection::Autosave));
    assert_eq!(set.remove("1942280"), None);
}

#[test]
fn writes_steam_format() {
    let mut set = ConfigSet::default();
    set.set("2784470", Selection::Workshop(3502665531));
    set.set("1593500", Selection::Autosave);
    let text = set.to_vdf();
    assert_eq!(
        text,
        "\"controller_config\"\n{\n\t\"2784470\"\n\t{\n\t\t\"workshop\"\t\t\"3502665531\"\n\t}\n\t\"1593500\"\n\t{\n\t\t\"autosave\"\t\t\"1\"\n\t}\n}\n"
    );
    assert_eq!(ConfigSet::parse(&text).unwrap(), set);
}

#[test]
fn bad_workshop_id_fails() {
    let text = "\"controller_config\" { \"1\" { \"workshop\" \"abc\" } }";
    assert!(matches!(ConfigSet::parse(text), Err(Error::Number { .. })));
}
