//! Per-controller config choices and paths.

use crate::error::{Error, number};
use crate::kv::{self, Obj};

const ROOT: &str = "controller_config";

/// Which config an app uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// Published config by file id.
    Workshop(u64),
    /// Valve template file name.
    Template(String),
    /// User's own saved config.
    Autosave,
    /// Kind this crate doesn't model.
    Other { key: String, value: String },
}

/// One configset_<controller>.vdf file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConfigSet {
    /// App id or name, then choice.
    pub entries: Vec<(String, Selection)>,
}

impl ConfigSet {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let (_, root) = kv::parse_root(text)?;
        let mut entries = Vec::new();
        for (app, body) in root.obj_pairs() {
            let Some((key, value)) = body.str_pairs().next() else {
                continue;
            };
            let selection = match key.to_ascii_lowercase().as_str() {
                "workshop" => Selection::Workshop(number("workshop", value)?),
                "template" => Selection::Template(value.to_string()),
                "autosave" if value == "1" => Selection::Autosave,
                _ => Selection::Other {
                    key: key.to_string(),
                    value: value.to_string(),
                },
            };
            entries.push((app.to_string(), selection));
        }
        Ok(Self { entries })
    }

    pub fn get(&self, app: &str) -> Option<&Selection> {
        self.entries
            .iter()
            .find(|(a, _)| a.eq_ignore_ascii_case(app))
            .map(|(_, s)| s)
    }

    /// Replace or append, order kept.
    pub fn set(&mut self, app: &str, selection: Selection) {
        match self
            .entries
            .iter_mut()
            .find(|(a, _)| a.eq_ignore_ascii_case(app))
        {
            Some(entry) => entry.1 = selection,
            None => self.entries.push((app.to_string(), selection)),
        }
    }

    pub fn remove(&mut self, app: &str) -> Option<Selection> {
        let at = self
            .entries
            .iter()
            .position(|(a, _)| a.eq_ignore_ascii_case(app))?;
        Some(self.entries.remove(at).1)
    }

    pub fn to_vdf(&self) -> String {
        let mut root = Obj::default();
        for (app, selection) in &self.entries {
            let mut body = Obj::default();
            match selection {
                Selection::Workshop(id) => body.push_str("workshop", id.to_string()),
                Selection::Template(name) => body.push_str("template", name.as_str()),
                Selection::Autosave => body.push_str("autosave", "1"),
                Selection::Other { key, value } => body.push_str(key.as_str(), value.as_str()),
            }
            root.push_obj(app.as_str(), body);
        }
        kv::write(ROOT, &root)
    }
}

/// Cloud app holding all configs.
pub const CLOUD_APP: u32 = 241100;

/// Steam Cloud root token prefix.
pub const CLOUD_ROOT: &str = "%GameInstall%";

/// configset file, relative to Configs.
pub fn configset_path(account_id: u32, controller: &str) -> String {
    format!("{account_id}/config/configset_{controller}.vdf")
}

/// Autosave file, relative to Configs.
pub fn autosave_path(account_id: u32, app: &str, controller: &str) -> String {
    format!("{account_id}/config/{app}/{controller}.vdf")
}

/// Cloud filename for a relative path.
pub fn cloud_name(relative: &str) -> String {
    format!("{CLOUD_ROOT}{relative}")
}

/// Relative path from a cloud filename.
pub fn relative_path(cloud_name: &str) -> Option<&str> {
    let head = cloud_name.get(..CLOUD_ROOT.len())?;
    head.eq_ignore_ascii_case(CLOUD_ROOT)
        .then(|| &cloud_name[CLOUD_ROOT.len()..])
}

#[cfg(test)]
mod tests;
