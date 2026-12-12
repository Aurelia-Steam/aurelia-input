use super::super::*;

fn output(keys: &[&str], mouse: (f32, f32)) -> Output {
    Output {
        keys: keys.iter().map(|k| k.to_string()).collect(),
        mouse,
        ..Output::default()
    }
}

fn key(c: u16, value: i32) -> Event {
    Event {
        kind: code::EV_KEY,
        code: c,
        value,
    }
}

#[test]
fn keys_send_edges_only() {
    let mut state = DesktopState::default();
    let space = keys::key_code("SPACE").unwrap();
    assert_eq!(
        state.frame(&output(&["SPACE"], (0.0, 0.0))),
        [key(space, 1)]
    );
    assert!(state.frame(&output(&["SPACE"], (0.0, 0.0))).is_empty());
    assert_eq!(state.frame(&output(&[], (0.0, 0.0))), [key(space, 0)]);
}

#[test]
fn sub_pixel_motion_accumulates() {
    let mut state = DesktopState::default();
    assert!(state.frame(&output(&[], (0.6, 0.0))).is_empty());
    let events = state.frame(&output(&[], (0.6, 0.0)));
    assert_eq!(
        events,
        [Event {
            kind: code::EV_REL,
            code: code::REL_X,
            value: 1
        }]
    );
}

#[test]
fn wheel_and_mouse_buttons() {
    let mut state = DesktopState::default();
    let out = Output {
        mouse_buttons: vec!["LEFT".into()],
        wheel: -1,
        ..Output::default()
    };
    let events = state.frame(&out);
    assert!(events.contains(&key(0x110, 1)));
    assert!(events.contains(&Event {
        kind: code::EV_REL,
        code: code::REL_WHEEL,
        value: -1
    }));
}
