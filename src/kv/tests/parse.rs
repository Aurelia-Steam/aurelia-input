use super::super::*;

#[test]
fn nested_objects_and_strings() {
    let doc = parse("\"root\"\n{\n\t\"a\"\t\t\"1\"\n\t\"b\"\n\t{\n\t\t\"c\"\t\t\"x y\"\n\t}\n}\n")
        .unwrap();
    let root = doc.obj("root").unwrap();
    assert_eq!(root.str("a"), Some("1"));
    assert_eq!(root.obj("b").unwrap().str("c"), Some("x y"));
}

#[test]
fn duplicate_keys_keep_order() {
    let doc = parse("\"g\" { \"id\" \"1\" } \"g\" { \"id\" \"2\" } \"g\" \"3\"").unwrap();
    let ids: Vec<_> = doc.objs("g").map(|o| o.str("id").unwrap()).collect();
    assert_eq!(ids, ["1", "2"]);
    assert_eq!(doc.strs("g").collect::<Vec<_>>(), ["3"]);
}

#[test]
fn keys_match_any_case() {
    let doc = parse("\"Timestamp\" \"5\"").unwrap();
    assert_eq!(doc.str("timestamp"), Some("5"));
}

#[test]
fn escapes_and_unknown_backslashes() {
    let doc = parse(r#""q" "say \"hi\"\n" "p" "C:\Games\x""#).unwrap();
    assert_eq!(doc.str("q"), Some("say \"hi\"\n"));
    assert_eq!(doc.str("p"), Some("C:\\Games\\x"));
}

#[test]
fn comments_bare_tokens_and_conditionals() {
    let text = "// header\nroot { key value [$WIN32] other \"x\" // trailing\n }";
    let doc = parse(text).unwrap();
    let root = doc.obj("root").unwrap();
    assert_eq!(root.str("key"), Some("value"));
    assert_eq!(root.str("other"), Some("x"));
}

#[test]
fn byte_order_mark_is_skipped() {
    let doc = parse("\u{feff}\"a\" \"b\"").unwrap();
    assert_eq!(doc.str("a"), Some("b"));
}

#[test]
fn empty_object() {
    let doc = parse("\"a\" { }").unwrap();
    assert!(doc.obj("a").unwrap().entries.is_empty());
}

#[test]
fn errors_carry_line_numbers() {
    let err = parse("\"a\"\n{\n\"b\" \"c\"\n").unwrap_err();
    assert_eq!(err.message, "unclosed '{'");
    assert_eq!(err.line, 4);
    assert_eq!(parse("}").unwrap_err().message, "unexpected '}'");
    assert_eq!(parse("\"a\"").unwrap_err().message, "key without a value");
    assert_eq!(
        parse("\"a\" \"b").unwrap_err().message,
        "unterminated string"
    );
}

#[test]
fn parse_root_needs_one_object() {
    let (key, obj) = parse_root("\"controller_config\" { \"1\" { } }").unwrap();
    assert_eq!(key, "controller_config");
    assert_eq!(obj.entries.len(), 1);
    assert!(parse_root("\"a\" \"b\"").is_err());
    assert!(parse_root("\"a\" { } \"b\" { }").is_err());
}
