//! Parse real configs from a folder.
//!
//! AURELIA_INPUT_CONFIGS=<dir> cargo test -- --ignored

use std::path::{Path, PathBuf};

use aurelia_input::{ConfigSet, ControllerConfig};

fn vdf_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            vdf_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "vdf") {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs AURELIA_INPUT_CONFIGS"]
fn every_real_config_parses() {
    let dir = std::env::var("AURELIA_INPUT_CONFIGS").expect("set AURELIA_INPUT_CONFIGS");
    let mut files = Vec::new();
    vdf_files(Path::new(&dir), &mut files);
    files.sort();
    assert!(!files.is_empty(), "no .vdf files under {dir}");
    let mut failures = Vec::new();
    for path in &files {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let name = path.file_name().unwrap().to_string_lossy();
        if text.trim_start().starts_with("\"controller_config\"") {
            match ConfigSet::parse(&text) {
                Ok(set) => println!("{name}: configset, {} apps", set.entries.len()),
                Err(e) => failures.push(format!("{}: {e}", path.display())),
            }
        } else if text.trim_start().starts_with("\"controller_mappings\"") {
            match ControllerConfig::parse(&text) {
                Ok(c) => println!(
                    "{name}: {:?}, {} groups, {} sets, {} bindings",
                    c.kind(),
                    c.groups.len(),
                    c.manifest.sets.len(),
                    c.bindings().count()
                ),
                Err(e) => failures.push(format!("{}: {e}", path.display())),
            }
        }
    }
    assert!(failures.is_empty(), "failed:\n{}", failures.join("\n"));
}

#[test]
#[ignore = "needs AURELIA_INPUT_CONFIGS"]
fn engine_maps_buttons_in_real_action_configs() {
    use aurelia_input::config::ConfigKind;
    use aurelia_input::{Button, Engine, PadState};
    let dir = std::env::var("AURELIA_INPUT_CONFIGS").expect("set AURELIA_INPUT_CONFIGS");
    let mut files = Vec::new();
    vdf_files(Path::new(&dir), &mut files);
    files.sort();
    let buttons = [
        Button::A,
        Button::B,
        Button::X,
        Button::Y,
        Button::DpadUp,
        Button::LeftBumper,
        Button::RightBumper,
        Button::Start,
        Button::Back,
        Button::LeftStick,
    ];
    for path in &files {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let Ok(config) = ControllerConfig::parse(&text) else {
            continue;
        };
        if !matches!(config.kind(), ConfigKind::Actions | ConfigKind::Mixed) {
            continue;
        }
        let names: Vec<String> = config
            .manifest
            .sets
            .iter()
            .map(|s| s.name.clone())
            .collect();
        let mut digital: Vec<String> = config
            .manifest
            .sets
            .iter()
            .flat_map(|s| s.digital.iter().map(|d| d.name.clone()))
            .collect();
        digital.sort();
        digital.dedup();
        let mut engine = Engine::new(config);
        println!("{}", path.file_name().unwrap().to_string_lossy());
        for set in &names {
            assert!(engine.activate_set(engine.action_set_handle(set).unwrap()));
            let mut line = Vec::new();
            for button in buttons {
                engine.update(&PadState::default().with(button));
                let fired: Vec<&str> = digital
                    .iter()
                    .filter(|d| {
                        engine
                            .digital_action_handle(d)
                            .is_some_and(|h| engine.digital(h).state)
                    })
                    .map(String::as_str)
                    .collect();
                if !fired.is_empty() {
                    line.push(format!("{button:?}→{}", fired.join("+")));
                }
            }
            println!("  {set}: {}", line.join(", "));
        }
    }
}
