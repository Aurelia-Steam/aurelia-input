use super::super::*;

const STRINGS: [&str; 6] = [
    "appinfo",
    "config",
    "steamcontrollertemplateindex",
    "steamcontrollerconfigdetails",
    "123",
    "controller_type",
];

/// One app's KeyValues.
fn key_values() -> Vec<u8> {
    let key = |out: &mut Vec<u8>, name: &str| {
        let i = STRINGS.iter().position(|s| *s == name).unwrap() as u32;
        out.extend(i.to_le_bytes());
    };
    let mut kv = Vec::new();
    kv.push(0);
    key(&mut kv, "appinfo");
    kv.push(0);
    key(&mut kv, "config");
    kv.push(2);
    key(&mut kv, "steamcontrollertemplateindex");
    kv.extend(4i32.to_le_bytes());
    kv.push(0);
    key(&mut kv, "steamcontrollerconfigdetails");
    kv.push(0);
    key(&mut kv, "123");
    kv.push(1);
    key(&mut kv, "controller_type");
    kv.extend(b"controller_ps5\0");
    kv.extend([8, 8, 8, 8, 8]);
    kv
}

/// A v29 file, one app.
fn file(app: u32) -> Vec<u8> {
    let mut entry = vec![0u8; 60];
    entry.extend(key_values());
    let mut out = Vec::new();
    out.extend(0x0756_4429u32.to_le_bytes());
    out.extend(1u32.to_le_bytes());
    let table_at = 16 + 8 + entry.len() + 4;
    out.extend((table_at as i64).to_le_bytes());
    out.extend(app.to_le_bytes());
    out.extend((entry.len() as u32).to_le_bytes());
    out.extend(entry);
    out.extend(0u32.to_le_bytes());
    out.extend((STRINGS.len() as u32).to_le_bytes());
    for s in STRINGS {
        out.extend(s.as_bytes());
        out.push(0);
    }
    out
}

/// A split file, two apps.
fn shard(app: u32) -> Vec<u8> {
    let mut body = vec![0u8; 20];
    body.extend(key_values());
    let strings: Vec<u8> = STRINGS.iter().flat_map(|s| s.bytes().chain([0])).collect();
    let mut index = Vec::new();
    // Another app comes first.
    for (id, offset, len) in [(1, 0, 0), (app, 3, body.len() as u32)] {
        for value in [id, offset, len, 5] {
            index.extend(value.to_le_bytes());
        }
        index.extend([0; 5]);
    }
    let mut out = Vec::new();
    for value in [
        V2A,
        1,
        shard_of(app),
        256,
        2,
        index.len() as u32,
        STRINGS.len() as u32,
        strings.len() as u32,
        body.len() as u32 + 3,
        0,
        0,
    ] {
        out.extend(value.to_le_bytes());
    }
    out.extend(index);
    out.extend(strings);
    out.extend([0; 3]);
    out.extend(body);
    out
}

#[test]
fn reads_one_apps_input_config() {
    let dir = std::env::temp_dir().join(format!("appinfo-test-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("appinfo")).unwrap();
    let check = || {
        let config = input_config(&dir, 977950).unwrap();
        assert_eq!(config.template_index, Some(4));
        assert_eq!(
            config.config_details,
            [(123, Some("controller_ps5".into()))]
        );
        assert_eq!(input_config(&dir, 1), None);
    };
    let old = dir.join("appinfo.vdf");
    std::fs::write(&old, file(977950)).unwrap();
    check();
    // Current clients split the file.
    std::fs::write(&old, b"").unwrap();
    let name = format!("appinfo/appinfo_{:02x}.vdf", shard_of(977950));
    std::fs::write(dir.join(name), shard(977950)).unwrap();
    check();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn truncated_split_file_is_rejected() {
    let bytes = shard(977950);
    assert!(app_obj(&bytes, 977950).is_some());
    for len in 0..bytes.len() - 1 {
        assert!(app_obj(&bytes[..len], 977950).is_none(), "{len}");
    }
}
