//! Steam controller_mappings config files.

use crate::binding::Binding;
use crate::error::{Error, number};
use crate::kv::{self, Obj};
use crate::manifest::ActionManifest;

/// One controller_*.vdf file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ControllerConfig {
    pub version: Option<u32>,
    pub revision: Option<u32>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub creator: Option<u64>,
    /// Source, e.g. template:// or workshop://.
    pub progenitor: Option<String>,
    pub url: Option<String>,
    pub controller_type: Option<String>,
    pub manifest: ActionManifest,
    pub groups: Vec<Group>,
    pub presets: Vec<Preset>,
    pub settings: Vec<(String, String)>,
}

/// Inputs sharing one mode.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Group {
    pub id: u32,
    /// e.g. dpad, joystick_move, four_buttons.
    pub mode: String,
    pub inputs: Vec<Input>,
    /// Analog action per set.
    pub game_actions: Vec<(String, String)>,
    pub settings: Vec<(String, String)>,
}

/// One physical input in a group.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Input {
    pub name: String,
    pub activators: Vec<Activator>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Activator {
    pub kind: ActivatorKind,
    pub bindings: Vec<Binding>,
    pub settings: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivatorKind {
    FullPress,
    StartPress,
    Release,
    LongPress,
    DoublePress,
    SoftPress,
    Chord,
    Other(String),
}

impl ActivatorKind {
    fn from_key(key: &str) -> Self {
        match key.to_ascii_lowercase().as_str() {
            "full_press" => Self::FullPress,
            "start_press" => Self::StartPress,
            "release" | "release_press" => Self::Release,
            "long_press" => Self::LongPress,
            "double_press" => Self::DoublePress,
            "soft_press" => Self::SoftPress,
            "chord" => Self::Chord,
            _ => Self::Other(key.to_string()),
        }
    }
}

/// Groups active for one action set.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Preset {
    pub id: u32,
    /// Action set or layer name.
    pub name: String,
    pub sources: Vec<SourceBinding>,
}

/// Group attached to a physical source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceBinding {
    pub group: u32,
    /// e.g. switch, dpad, right_joystick.
    pub source: String,
    pub active: bool,
    pub modeshift: bool,
}

/// What a config needs at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigKind {
    /// Only Steam Input API actions.
    Actions,
    /// Only virtual pad, keys, mouse.
    Emulation,
    /// Both kinds of bindings.
    Mixed,
    /// No gameplay bindings at all.
    Empty,
}

impl ControllerConfig {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let (_, root) = kv::parse_root(text)?;
        Self::from_kv(&root)
    }

    pub fn from_kv(root: &Obj) -> Result<Self, Error> {
        let text = |key: &str| root.str(key).map(str::to_string);
        Ok(Self {
            version: opt_num(root, "version")?,
            revision: opt_num(root, "revision")?,
            title: text("title"),
            description: text("description"),
            // Steam writes -1 for none.
            creator: root.str("creator").and_then(|v| v.trim().parse().ok()),
            progenitor: text("progenitor"),
            url: text("url"),
            controller_type: text("controller_type"),
            manifest: ActionManifest::from_config(root),
            groups: root.objs("group").map(group).collect::<Result<_, _>>()?,
            presets: root.objs("preset").map(preset).collect::<Result<_, _>>()?,
            settings: pairs(root.obj("settings")),
        })
    }

    /// Every binding, in file order.
    pub fn bindings(&self) -> impl Iterator<Item = &Binding> {
        self.groups
            .iter()
            .flat_map(|g| &g.inputs)
            .flat_map(|i| &i.activators)
            .flat_map(|a| &a.bindings)
    }

    /// Decide by bindings, not flags.
    pub fn kind(&self) -> ConfigKind {
        let actions = self.manifest.has_actions()
            || self.groups.iter().any(|g| !g.game_actions.is_empty())
            || self.bindings().any(|b| b.command.is_game_action());
        let emulation = self.bindings().any(|b| b.command.is_emulation())
            || self.legacy_groups().any(Group::emits_directly);
        match (actions, emulation) {
            (true, true) => ConfigKind::Mixed,
            (true, false) => ConfigKind::Actions,
            (false, true) => ConfigKind::Emulation,
            (false, false) => ConfigKind::Empty,
        }
    }

    /// Layers follow their parent set.
    fn is_legacy(&self, name: &str) -> bool {
        if let Some(set) = self.manifest.set(name) {
            return set.legacy;
        }
        match self.manifest.layer(name) {
            Some(layer) => match layer
                .parent_set
                .as_deref()
                .and_then(|p| self.manifest.set(p))
            {
                Some(parent) => parent.legacy,
                None => layer.actions.legacy,
            },
            None => true,
        }
    }

    /// Groups active in legacy sets.
    fn legacy_groups(&self) -> impl Iterator<Item = &Group> {
        let legacy = |p: &&Preset| self.is_legacy(&p.name);
        let ids: Vec<u32> = self
            .presets
            .iter()
            .filter(legacy)
            .flat_map(|p| &p.sources)
            .filter(|s| s.active)
            .map(|s| s.group)
            .collect();
        let unbound = self.presets.is_empty();
        self.groups
            .iter()
            .filter(move |g| unbound || ids.contains(&g.id))
    }

    pub fn group(&self, id: u32) -> Option<&Group> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub fn preset(&self, name: &str) -> Option<&Preset> {
        self.presets
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
    }
}

impl ActivatorKind {
    /// Fires while held; no pressure sensing.
    pub fn is_press(&self) -> bool {
        matches!(self, Self::FullPress | Self::SoftPress)
    }
}

impl Group {
    /// Mode outputs without binding strings.
    pub fn emits_directly(&self) -> bool {
        self.game_actions.is_empty()
            && matches!(
                self.mode.as_str(),
                "absolute_mouse"
                    | "joystick_mouse"
                    | "mouse_joystick"
                    | "joystick_camera"
                    | "joystick_move"
                    | "flickstick"
                    | "gyro_to_mouse"
                    | "trigger"
            )
    }
}

/// Optional numeric header field.
fn opt_num<T: std::str::FromStr>(root: &Obj, key: &'static str) -> Result<Option<T>, Error> {
    root.str(key).map(|v| number(key, v)).transpose()
}

fn pairs(obj: Option<&Obj>) -> Vec<(String, String)> {
    obj.map(|o| {
        o.str_pairs()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    })
    .unwrap_or_default()
}

fn group(obj: &Obj) -> Result<Group, Error> {
    let id = number("group id", obj.str("id").ok_or(Error::Missing("group id"))?)?;
    let mut inputs = Vec::new();
    for (name, body) in obj.obj("inputs").into_iter().flat_map(Obj::obj_pairs) {
        let mut activators = Vec::new();
        for (key, act) in body.obj("activators").into_iter().flat_map(Obj::obj_pairs) {
            let bindings = act
                .obj("bindings")
                .into_iter()
                .flat_map(|b| b.strs("binding"))
                .map(Binding::parse)
                .collect::<Result<_, _>>()?;
            activators.push(Activator {
                kind: ActivatorKind::from_key(key),
                bindings,
                settings: pairs(act.obj("settings")),
            });
        }
        inputs.push(Input {
            name: name.to_string(),
            activators,
        });
    }
    Ok(Group {
        id,
        mode: obj.str("mode").unwrap_or_default().to_string(),
        inputs,
        game_actions: pairs(obj.obj("gameactions")),
        settings: pairs(obj.obj("settings")),
    })
}

fn preset(obj: &Obj) -> Result<Preset, Error> {
    let id = number(
        "preset id",
        obj.str("id").ok_or(Error::Missing("preset id"))?,
    )?;
    let mut sources = Vec::new();
    for (group_id, spec) in obj
        .obj("group_source_bindings")
        .into_iter()
        .flat_map(Obj::str_pairs)
    {
        let mut words = spec.split_whitespace();
        let source = words.next().ok_or(Error::Missing("group source"))?;
        let flags: Vec<&str> = words.collect();
        sources.push(SourceBinding {
            group: number("group source id", group_id)?,
            source: source.to_string(),
            active: flags.contains(&"active"),
            modeshift: flags.contains(&"modeshift"),
        });
    }
    Ok(Preset {
        id,
        name: obj.str("name").unwrap_or_default().to_string(),
        sources,
    })
}

#[cfg(test)]
mod tests;
