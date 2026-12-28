//! Steam's app metadata cache, one app.
//!
//! Binary KeyValues: `appcache/appinfo.vdf` in formats v28 and v29, or since late
//! 2026 one of 256 files, `appcache/appinfo/appinfo_XX.vdf`, in format v2a.
//!
//! Format reference: <https://github.com/xPaw/SteamAppInfo>.

use std::path::Path;

use crate::kv::Obj;

const V28: u32 = 0x0756_4428;
const V29: u32 = 0x0756_4429;
const V2A: u32 = 0x0756_442A;
/// Entry bytes before its KeyValues.
const ENTRY_HEAD: usize = 60;
/// Bytes before a split file's index.
const SHARD_HEAD: usize = 44;
/// SHA-1 before a split file's KeyValues.
const SHA1: usize = 20;

/// Steam Input defaults of an app.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputConfig {
    /// Which default layout Steam uses.
    pub template_index: Option<i32>,
    /// Developer workshop layouts, with controller.
    pub config_details: Vec<(u64, Option<String>)>,
    /// Game's own Steam Input manifest.
    pub manifest_path: Option<String>,
}

/// Steam Input config of `app`.
pub fn input_config(appcache: &Path, app: u32) -> Option<InputConfig> {
    let shard = appcache.join(format!("appinfo/appinfo_{:02x}.vdf", shard_of(app)));
    // Older clients keep one file.
    let data = std::fs::read(shard)
        .or_else(|_| std::fs::read(appcache.join("appinfo.vdf")))
        .ok()?;
    let root = app_obj(&data, app)?;
    let config = root.obj("appinfo").unwrap_or(&root).obj("config")?;
    let details = config
        .obj("steamcontrollerconfigdetails")
        .map(|d| {
            d.obj_pairs()
                .filter_map(|(id, o)| {
                    Some((
                        id.parse().ok()?,
                        o.str("controller_type").map(str::to_string),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    Some(InputConfig {
        template_index: config
            .str("steamcontrollertemplateindex")
            .and_then(|v| v.parse().ok()),
        config_details: details,
        manifest_path: config.str("steaminputmanifestpath").map(str::to_string),
    })
}

/// Which split file holds `app`.
fn shard_of(app: u32) -> u32 {
    // MurmurHash3's finalizer.
    let mut h = app;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    h & 0xFF
}

/// One app from a split file.
fn shard_obj(data: &[u8], app: u32) -> Option<Obj> {
    let field = |n: usize| usize::try_from(u32_at(data, n * 4)?).ok();
    let (count, index_len) = (field(4)?, field(5)?);
    let (string_count, strings_len) = (field(6)?, field(7)?);
    let table = SHARD_HEAD.checked_add(index_len)?;
    let bodies = table.checked_add(strings_len)?;
    let mut at = SHARD_HEAD;
    for _ in 0..count {
        let entry = |n: usize| usize::try_from(u32_at(data, at + n * 4)?).ok();
        if u32_at(data, at)? == app {
            let start = bodies.checked_add(entry(1)?)?;
            let strings = strings_at(data, table, string_count)?;
            let mut reader = Reader {
                data: data.get(..start.checked_add(entry(2)?)?)?,
                pos: start + SHA1,
                strings: Some(&strings),
            };
            return reader.obj();
        }
        at = at.checked_add(16)?.checked_add(entry(3)?)?;
    }
    None
}

/// One app's KeyValues, decoded.
pub(crate) fn app_obj(data: &[u8], app: u32) -> Option<Obj> {
    let magic = u32_at(data, 0)?;
    let (strings, mut off) = match magic {
        V29 => {
            let table =
                usize::try_from(i64::from_le_bytes(data.get(8..16)?.try_into().ok()?)).ok()?;
            (Some(string_table(data, table)?), 16)
        }
        V28 => (None, 8),
        V2A => return shard_obj(data, app),
        _ => return None,
    };
    loop {
        let id = u32_at(data, off)?;
        if id == 0 {
            return None;
        }
        let size = usize::try_from(u32_at(data, off + 4)?).ok()?;
        let body = off + 8;
        if id == app {
            let mut reader = Reader {
                data: data.get(..body + size)?,
                pos: body + ENTRY_HEAD,
                strings: strings.as_deref(),
            };
            return reader.obj();
        }
        off = body + size;
    }
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn string_table(data: &[u8], at: usize) -> Option<Vec<String>> {
    let count = usize::try_from(u32_at(data, at)?).ok()?;
    strings_at(data, at + 4, count)
}

fn strings_at(data: &[u8], mut pos: usize, count: usize) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for _ in 0..count {
        let len = data.get(pos..)?.iter().position(|&b| b == 0)?;
        out.push(String::from_utf8_lossy(&data[pos..pos + len]).into_owned());
        pos += len + 1;
    }
    Some(out)
}

/// Binary KeyValues cursor.
struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    strings: Option<&'a [String]>,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let bytes = self.data.get(self.pos..self.pos + n)?;
        self.pos += n;
        Some(bytes)
    }

    fn cstr(&mut self) -> Option<String> {
        let len = self.data.get(self.pos..)?.iter().position(|&b| b == 0)?;
        let text = String::from_utf8_lossy(self.take(len)?).into_owned();
        self.pos += 1;
        Some(text)
    }

    fn key(&mut self) -> Option<String> {
        match self.strings {
            Some(table) => {
                let i = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
                table.get(usize::try_from(i).ok()?).cloned()
            }
            None => self.cstr(),
        }
    }

    fn obj(&mut self) -> Option<Obj> {
        let mut obj = Obj::default();
        loop {
            let kind = *self.take(1)?.first()?;
            if kind == 8 {
                return Some(obj);
            }
            let key = self.key()?;
            match kind {
                0 => {
                    let child = self.obj()?;
                    obj.push_obj(key, child);
                }
                1 => {
                    let text = self.cstr()?;
                    obj.push_str(key, text);
                }
                2 => {
                    let v = i32::from_le_bytes(self.take(4)?.try_into().ok()?);
                    obj.push_str(key, v.to_string());
                }
                3 => {
                    let v = f32::from_le_bytes(self.take(4)?.try_into().ok()?);
                    obj.push_str(key, v.to_string());
                }
                7 => {
                    let v = u64::from_le_bytes(self.take(8)?.try_into().ok()?);
                    obj.push_str(key, v.to_string());
                }
                10 => {
                    let v = i64::from_le_bytes(self.take(8)?.try_into().ok()?);
                    obj.push_str(key, v.to_string());
                }
                _ => return None,
            }
        }
    }
}

#[cfg(test)]
mod tests;
