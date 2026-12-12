//! Steam's appcache/appinfo.vdf, one app.
//!
//! Binary KeyValues, formats v28 and v29.

use std::path::Path;

use crate::kv::Obj;

const V28: u32 = 0x0756_4428;
const V29: u32 = 0x0756_4429;
/// Entry bytes before its KeyValues.
const ENTRY_HEAD: usize = 60;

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
pub fn input_config(file: &Path, app: u32) -> Option<InputConfig> {
    let data = std::fs::read(file).ok()?;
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
    let mut pos = at + 4;
    let mut out = Vec::with_capacity(count);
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
