use std::path::PathBuf;

use super::super::*;

const PUCK: u16 = 0x1304;

fn node(name: &str, parent: &str, event: u32) -> Option<InputNode> {
    let kind = classify(name, VALVE, PUCK)?;
    Some(InputNode {
        kind,
        parent: PathBuf::from(parent),
        event: PathBuf::from(format!("/dev/input/event{event}")),
        name: name.into(),
        vendor: VALVE,
        product: PUCK,
        version: 0x111,
    })
}

#[test]
fn classify_by_name_and_ids() {
    assert_eq!(
        classify("Wireless Steam Controller", VALVE, PUCK),
        Some(NodeKind::Gamepad)
    );
    assert_eq!(
        classify("Steam Controller", VALVE, 0x1302),
        Some(NodeKind::Gamepad)
    );
    assert_eq!(classify(MOTION_NAME, VALVE, PUCK), Some(NodeKind::Motion));
    // hid-input's generic puck device.
    assert_eq!(
        classify("Valve Software Steam Controller Puck", VALVE, PUCK),
        None
    );
    // 2015 controller, same name.
    assert_eq!(classify("Steam Controller", VALVE, 0x1102), None);
    assert_eq!(classify("Steam Controller", 0x045e, PUCK), None);
}

#[test]
fn pairs_by_hid_parent() {
    let a = "/sys/devices/usb1/1-1/1-1:1.2/0003:28DE:1304.0015";
    let b = "/sys/devices/usb1/1-1/1-1:1.3/0003:28DE:1304.0017";
    let nodes = [
        node(MOTION_NAME, b, 31),
        node("Wireless Steam Controller", a, 20),
        node("Wireless Steam Controller", b, 30),
        node(MOTION_NAME, a, 21),
    ];
    let found = pair(nodes.into_iter().flatten().collect());
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].gamepad.event, PathBuf::from("/dev/input/event20"));
    assert_eq!(
        found[0].motion.as_ref().map(|m| m.event.clone()),
        Some(PathBuf::from("/dev/input/event21"))
    );
    assert_eq!(found[1].gamepad.event, PathBuf::from("/dev/input/event30"));
}

#[test]
fn motion_alone_is_no_controller() {
    let p = "/sys/devices/x/0003:28DE:1304.0015";
    let found = pair(node(MOTION_NAME, p, 5).into_iter().collect());
    assert!(found.is_empty());
    let found = pair(
        node("Wireless Steam Controller", p, 4)
            .into_iter()
            .collect(),
    );
    assert_eq!(found.len(), 1);
    assert!(found[0].motion.is_none());
}

#[test]
fn sysfs_text_parsing() {
    assert_eq!(parse_hex("28de\n"), Some(VALVE));
    assert_eq!(parse_hex("1304"), Some(PUCK));
    assert_eq!(parse_hex("zz"), None);
    assert!(lizard_on("Y\n"));
    assert!(!lizard_on("N\n"));
}
