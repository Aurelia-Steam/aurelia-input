use super::super::*;

/// A v29 file, one app.
fn file(app: u32) -> Vec<u8> {
    let strings = [
        "appinfo",
        "config",
        "steamcontrollertemplateindex",
        "steamcontrollerconfigdetails",
        "123",
        "controller_type",
    ];
    let key = |out: &mut Vec<u8>, name: &str| {
        let i = strings.iter().position(|s| *s == name).unwrap() as u32;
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
    let mut entry = vec![0u8; 60];
    entry.extend(kv);
    let mut out = Vec::new();
    out.extend(0x0756_4429u32.to_le_bytes());
    out.extend(1u32.to_le_bytes());
    let table_at = 16 + 8 + entry.len() + 4;
    out.extend((table_at as i64).to_le_bytes());
    out.extend(app.to_le_bytes());
    out.extend((entry.len() as u32).to_le_bytes());
    out.extend(entry);
    out.extend(0u32.to_le_bytes());
    out.extend((strings.len() as u32).to_le_bytes());
    for s in strings {
        out.extend(s.as_bytes());
        out.push(0);
    }
    out
}

#[test]
fn reads_one_apps_input_config() {
    let dir = std::env::temp_dir().join(format!("appinfo-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("appinfo.vdf");
    std::fs::write(&path, file(977950)).unwrap();
    let config = input_config(&path, 977950).unwrap();
    assert_eq!(config.template_index, Some(4));
    assert_eq!(
        config.config_details,
        [(123, Some("controller_ps5".into()))]
    );
    assert_eq!(input_config(&path, 1), None);
    std::fs::remove_dir_all(dir).unwrap();
}
