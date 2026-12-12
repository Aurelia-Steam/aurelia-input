use super::super::*;

#[test]
fn parses_call_with_params() {
    let r = parse(r#"{"jsonrpc":"2.0","id":7,"method":"layouts.get","params":{"id":"desktop"}}"#)
        .unwrap();
    assert_eq!(r.id, Some(json!(7)));
    assert_eq!(r.method, "layouts.get");
    assert_eq!(r.params["id"], "desktop");
}

#[test]
fn bad_lines_become_error_replies() {
    let reply: Value = serde_json::from_str(&parse("{nope").unwrap_err()).unwrap();
    assert_eq!(reply["error"]["code"], code::PARSE);
    let reply: Value =
        serde_json::from_str(&parse(r#"{"id":1,"method":"x"}"#).unwrap_err()).unwrap();
    assert_eq!(reply["error"]["code"], code::INVALID_REQUEST);
    assert_eq!(reply["id"], 1);
}

#[test]
fn replies_and_events_are_single_lines() {
    let ok = result(&json!(1), &json!({ "a": [1, 2] }));
    assert!(!ok.contains('\n'));
    let e = error(
        &json!(2),
        &RpcError::not_found("no layout x").with_data(json!({ "id": "x" })),
    );
    let e: Value = serde_json::from_str(&e).unwrap();
    assert_eq!(e["error"]["data"]["id"], "x");
    let ev: Value = serde_json::from_str(&event("mode", json!({ "mode": "desktop" }))).unwrap();
    assert_eq!(ev["method"], "event");
    assert_eq!(ev["params"]["topic"], "mode");
}

#[test]
fn typed_params_accept_missing() {
    #[derive(serde::Deserialize)]
    struct P {
        #[serde(default)]
        id: Option<String>,
    }
    let p: P = params(&Value::Null).unwrap();
    assert!(p.id.is_none());
    assert!(params::<P>(&json!({ "id": 3 })).is_err());
}
