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
