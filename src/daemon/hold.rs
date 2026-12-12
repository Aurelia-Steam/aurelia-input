//! Holds puck hidraw nodes, like Steam.
//!
//! Any open hidraw makes hid-steam drop
//! its gamepad evdev for that interface.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::device::hidsteam::{TRITON_PRODUCTS, VALVE};

/// Rescan for hotplugged pucks.
const RESCAN: Duration = Duration::from_secs(2);

/// Open hidraw nodes, by path.
#[derive(Default)]
pub struct HidrawHold {
    open: BTreeMap<PathBuf, File>,
    last_scan: Option<Instant>,
}

impl HidrawHold {
    /// Open new nodes, drop vanished ones.
    pub fn refresh(&mut self) {
        if self.last_scan.is_some_and(|t| t.elapsed() < RESCAN) {
            return;
        }
        self.last_scan = Some(Instant::now());
        let wanted = triton_nodes(Path::new("/sys/class/hidraw"));
        self.open.retain(|path, _| wanted.contains(path));
        for path in wanted {
            if self.open.contains_key(&path) {
                continue;
            }
            match File::open(&path) {
                Ok(file) => {
                    eprintln!("aurelia-input: holding {}", path.display());
                    self.open.insert(path, file);
                }
                Err(e) => eprintln!("aurelia-input: {}: {e}", path.display()),
            }
        }
    }

    /// Paths currently held.
    pub fn held(&self) -> impl Iterator<Item = &Path> {
        self.open.keys().map(PathBuf::as_path)
    }
}

/// /dev/hidrawN of every Triton interface.
fn triton_nodes(class: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(class) else {
        return Vec::new();
    };
    let mut nodes: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| {
            std::fs::read_to_string(e.path().join("device/uevent"))
                .ok()
                .and_then(|u| hid_id(&u))
                .is_some_and(|(v, p)| v == VALVE && TRITON_PRODUCTS.contains(&p))
        })
        .map(|e| Path::new("/dev").join(e.file_name()))
        .collect();
    nodes.sort();
    nodes
}

/// Vendor and product from HID_ID.
pub(crate) fn hid_id(uevent: &str) -> Option<(u16, u16)> {
    let id = uevent.lines().find_map(|l| l.strip_prefix("HID_ID="))?;
    let mut parts = id.split(':').skip(1);
    let vendor = u32::from_str_radix(parts.next()?, 16).ok()?;
    let product = u32::from_str_radix(parts.next()?, 16).ok()?;
    Some((u16::try_from(vendor).ok()?, u16::try_from(product).ok()?))
}

#[cfg(test)]
mod tests;
