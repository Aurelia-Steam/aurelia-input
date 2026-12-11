//! Action sets, layers and localization.

use std::collections::HashMap;

use crate::kv::Obj;

/// A game's declared actions.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ActionManifest {
    pub sets: Vec<ActionSet>,
    pub layers: Vec<ActionLayer>,
    /// Language, then token, then text.
    pub localization: HashMap<String, HashMap<String, String>>,
}

/// One action set or layer body.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ActionSet {
    pub name: String,
    pub title: String,
    /// Old-style set without actions.
    pub legacy: bool,
    pub analog: Vec<AnalogAction>,
    pub digital: Vec<DigitalAction>,
    /// Layer names this set lists.
    pub layer_names: Vec<String>,
}

/// Layer stacked on a set.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ActionLayer {
    pub actions: ActionSet,
    pub parent_set: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalogSource {
    StickPadGyro,
    AnalogTrigger,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnalogAction {
    pub name: String,
    pub title: String,
    pub source: AnalogSource,
    /// e.g. joystick_move, absolute_mouse.
    pub input_mode: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigitalAction {
    pub name: String,
    pub title: String,
}

impl ActionManifest {
    /// Read from a config root.
    pub fn from_config(root: &Obj) -> Self {
        let sets = root
            .obj("actions")
            .map(|a| a.obj_pairs().map(|(n, o)| set(n, o)).collect())
            .unwrap_or_default();
        let layers = root
            .obj("action_layers")
            .map(|a| {
                a.obj_pairs()
                    .map(|(n, o)| ActionLayer {
                        actions: set(n, o),
                        parent_set: o.str("parent_set_name").map(str::to_string),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let localization = root
            .obj("localization")
            .map(|l| {
                l.obj_pairs()
                    .map(|(lang, tokens)| {
                        let map = tokens
                            .str_pairs()
                            .map(|(k, v)| (k.to_ascii_lowercase(), v.to_string()))
                            .collect();
                        (lang.to_ascii_lowercase(), map)
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            sets,
            layers,
            localization,
        }
    }

    /// True if any set declares actions.
    pub fn has_actions(&self) -> bool {
        let busy = |s: &ActionSet| !s.analog.is_empty() || !s.digital.is_empty();
        self.sets.iter().any(busy) || self.layers.iter().any(|l| busy(&l.actions))
    }

    pub fn set(&self, name: &str) -> Option<&ActionSet> {
        self.sets.iter().find(|s| s.name.eq_ignore_ascii_case(name))
    }

    pub fn layer(&self, name: &str) -> Option<&ActionLayer> {
        self.layers
            .iter()
            .find(|l| l.actions.name.eq_ignore_ascii_case(name))
    }

    /// Resolve "#Token" titles; English fallback.
    pub fn localize<'a>(&'a self, language: &str, title: &'a str) -> &'a str {
        let Some(token) = title.strip_prefix('#') else {
            return title;
        };
        let token = token.to_ascii_lowercase();
        [language.to_ascii_lowercase(), "english".to_string()]
            .iter()
            .find_map(|lang| self.localization.get(lang)?.get(&token))
            .map_or(title, String::as_str)
    }
}

fn set(name: &str, obj: &Obj) -> ActionSet {
    let mut analog = Vec::new();
    if let Some(group) = obj.obj("StickPadGyro") {
        for (action, body) in group.obj_pairs() {
            analog.push(AnalogAction {
                name: action.to_string(),
                title: body.str("title").unwrap_or_default().to_string(),
                source: AnalogSource::StickPadGyro,
                input_mode: body.str("input_mode").map(str::to_string),
            });
        }
    }
    if let Some(group) = obj.obj("AnalogTrigger") {
        for (action, title) in group.str_pairs() {
            analog.push(AnalogAction {
                name: action.to_string(),
                title: title.to_string(),
                source: AnalogSource::AnalogTrigger,
                input_mode: None,
            });
        }
    }
    let digital = obj
        .obj("Button")
        .map(|b| {
            b.str_pairs()
                .map(|(n, t)| DigitalAction {
                    name: n.to_string(),
                    title: t.to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    let layer_names = obj
        .obj("Layers")
        .map(|l| l.str_pairs().map(|(n, _)| n.to_string()).collect())
        .unwrap_or_default();
    ActionSet {
        name: name.to_string(),
        title: obj.str("title").unwrap_or_default().to_string(),
        legacy: obj.str("legacy_set") == Some("1"),
        analog,
        digital,
        layer_names,
    }
}

#[cfg(test)]
mod tests;
