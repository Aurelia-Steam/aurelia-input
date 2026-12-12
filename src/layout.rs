//! Launcher-friendly JSON layouts.
//!
//! Maps physical sources to modes.
//! It converts to Steam's config model.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::binding::{Binding, Command};
use crate::config::{
    Activator, ActivatorKind, ControllerConfig, Group, Input, Preset, SourceBinding,
};

/// Preset name for converted layouts.
pub const PRESET_NAME: &str = "Default";

/// One controller layout.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Physical source id to mapping.
    #[serde(default)]
    pub sources: BTreeMap<String, SourceMap>,
}

/// What one physical source does.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SourceMap {
    pub mode: String,
    /// Input id to bindings.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inputs: BTreeMap<String, Vec<Bind>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, Setting>,
}

/// Setting value, number or text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Setting {
    Number(f64),
    Text(String),
}

impl Setting {
    /// Numbers when they parse.
    pub fn parse(text: &str) -> Self {
        match text.trim().parse::<f64>() {
            Ok(n) if n.is_finite() => Self::Number(n),
            _ => Self::Text(text.to_string()),
        }
    }

    /// Steam's string form.
    pub fn to_steam(&self) -> String {
        match self {
            Self::Number(n) if n.fract() == 0.0 && n.abs() < 1e15 => format!("{}", *n as i64),
            Self::Number(n) => n.to_string(),
            Self::Text(t) => t.clone(),
        }
    }
}

/// One binding on an input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bind {
    /// When it fires; press by default.
    #[serde(default, skip_serializing_if = "Trigger::is_press")]
    pub on: Trigger,
    #[serde(flatten)]
    pub action: Action,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl Bind {
    /// Press binding without label.
    pub fn press(action: Action) -> Self {
        Self {
            on: Trigger::Press,
            action,
            label: None,
        }
    }
}

/// Activator, Steam's name for when.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    #[default]
    Press,
    Release,
    LongPress,
    DoublePress,
    StartPress,
}

impl Trigger {
    pub fn is_press(&self) -> bool {
        *self == Self::Press
    }

    fn to_kind(self) -> ActivatorKind {
        match self {
            Self::Press => ActivatorKind::FullPress,
            Self::Release => ActivatorKind::Release,
            Self::LongPress => ActivatorKind::LongPress,
            Self::DoublePress => ActivatorKind::DoublePress,
            Self::StartPress => ActivatorKind::StartPress,
        }
    }

    fn from_kind(kind: &ActivatorKind) -> Option<Self> {
        Some(match kind {
            ActivatorKind::FullPress | ActivatorKind::SoftPress => Self::Press,
            ActivatorKind::Release => Self::Release,
            ActivatorKind::LongPress => Self::LongPress,
            ActivatorKind::DoublePress => Self::DoublePress,
            ActivatorKind::StartPress => Self::StartPress,
            ActivatorKind::Chord | ActivatorKind::Other(_) => return None,
        })
    }
}

/// What a binding emits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Virtual Xbox button, e.g. "a".
    Xinput(String),
    /// Keyboard key, e.g. "SPACE".
    Key(String),
    /// Mouse button, e.g. "LEFT".
    Mouse(String),
    /// SCROLL_UP or SCROLL_DOWN.
    Wheel(String),
    /// Steam Input API action.
    GameAction { set: String, action: String },
    /// Raw Steam binding string.
    Steam(String),
}

impl Action {
    fn to_binding(&self, label: Option<String>) -> Binding {
        let command = match self {
            Self::Xinput(b) => Command::Xinput(b.to_ascii_lowercase()),
            Self::Key(k) => Command::KeyPress(k.to_ascii_uppercase()),
            Self::Mouse(m) => Command::MouseButton(m.to_ascii_uppercase()),
            Self::Wheel(w) => Command::MouseWheel(w.to_ascii_uppercase()),
            Self::GameAction { set, action } => Command::GameAction {
                set: set.clone(),
                action: action.clone(),
            },
            Self::Steam(raw) => match Binding::parse(raw) {
                Ok(b) => b.command,
                Err(_) => Command::Other {
                    kind: raw.clone(),
                    args: Vec::new(),
                },
            },
        };
        Binding { command, label }
    }

    fn from_command(command: &Command) -> Self {
        match command {
            Command::Xinput(b) => Self::Xinput(b.clone()),
            Command::KeyPress(k) => Self::Key(k.to_ascii_uppercase()),
            Command::MouseButton(m) => Self::Mouse(m.to_ascii_uppercase()),
            Command::MouseWheel(w) => Self::Wheel(w.to_ascii_uppercase()),
            Command::GameAction { set, action } => Self::GameAction {
                set: set.clone(),
                action: action.clone(),
            },
            Command::ControllerAction(args) => {
                Self::Steam(format!("controller_action {}", args.join(" ")))
            }
            Command::Other { kind, args } if args.is_empty() => Self::Steam(kind.clone()),
            Command::Other { kind, args } => Self::Steam(format!("{kind} {}", args.join(" "))),
        }
    }
}

/// Layout read from a Steam config.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Imported {
    pub layout: Layout,
    /// What didn't carry over.
    pub warnings: Vec<String>,
}

impl Layout {
    /// Steam config with one preset.
    pub fn to_config(&self) -> ControllerConfig {
        let mut groups = Vec::new();
        let mut sources = Vec::new();
        for (index, (source, map)) in self.sources.iter().enumerate() {
            let id = index as u32 + 1;
            groups.push(map.to_group(id));
            sources.push(SourceBinding {
                group: id,
                source: source.clone(),
                active: true,
                modeshift: false,
            });
        }
        ControllerConfig {
            title: Some(self.name.clone()),
            description: (!self.description.is_empty()).then(|| self.description.clone()),
            groups,
            presets: vec![Preset {
                id: 0,
                name: PRESET_NAME.into(),
                sources,
            }],
            ..ControllerConfig::default()
        }
    }

    /// Flatten one Steam config set.
    pub fn from_config(config: &ControllerConfig, set: Option<&str>) -> Result<Imported, String> {
        let preset = match set {
            Some(name) => config
                .preset(name)
                .ok_or_else(|| format!("no action set {name}"))?,
            None => config.presets.first().ok_or("config has no presets")?,
        };
        let mut warnings = Vec::new();
        let named = config.manifest.sets.len() + config.manifest.layers.len();
        if named > 1 {
            warnings.push(format!(
                "only set {} imported, {} others dropped",
                preset.name,
                named - 1
            ));
        }
        let mut sources = BTreeMap::new();
        for binding in &preset.sources {
            if binding.modeshift || !binding.active {
                if binding.modeshift {
                    warnings.push(format!("{}: mode shift dropped", binding.source));
                }
                continue;
            }
            let Some(group) = config.group(binding.group) else {
                warnings.push(format!(
                    "{}: missing group {}",
                    binding.source, binding.group
                ));
                continue;
            };
            if !group.game_actions.is_empty() {
                warnings.push(format!("{}: analog game action dropped", binding.source));
            }
            let map = SourceMap::from_group(group, &binding.source, &mut warnings);
            sources.insert(binding.source.clone(), map);
        }
        Ok(Imported {
            layout: Layout {
                // Skip localisation tokens like #Title.
                name: config
                    .title
                    .clone()
                    .filter(|t| !t.starts_with('#'))
                    .unwrap_or_default(),
                description: config.description.clone().unwrap_or_default(),
                sources,
            },
            warnings,
        })
    }
}

impl SourceMap {
    fn to_group(&self, id: u32) -> Group {
        let inputs = self
            .inputs
            .iter()
            .map(|(name, binds)| {
                let mut activators: Vec<Activator> = Vec::new();
                for bind in binds {
                    let kind = bind.on.to_kind();
                    let binding = bind.action.to_binding(bind.label.clone());
                    match activators.iter_mut().find(|a| a.kind == kind) {
                        Some(a) => a.bindings.push(binding),
                        None => activators.push(Activator {
                            kind,
                            bindings: vec![binding],
                            settings: Vec::new(),
                        }),
                    }
                }
                Input {
                    name: name.clone(),
                    activators,
                }
            })
            .collect();
        Group {
            id,
            mode: self.mode.clone(),
            inputs,
            game_actions: Vec::new(),
            settings: self
                .settings
                .iter()
                .map(|(k, v)| (k.clone(), v.to_steam()))
                .collect(),
        }
    }

    fn from_group(group: &Group, source: &str, warnings: &mut Vec<String>) -> Self {
        let mut inputs = BTreeMap::new();
        for input in &group.inputs {
            let mut binds = Vec::new();
            for activator in &input.activators {
                let Some(on) = Trigger::from_kind(&activator.kind) else {
                    warnings.push(format!(
                        "{source}/{}: {:?} activator dropped",
                        input.name, activator.kind
                    ));
                    continue;
                };
                binds.extend(activator.bindings.iter().map(|b| Bind {
                    on,
                    action: Action::from_command(&b.command),
                    label: b.label.clone(),
                }));
            }
            if !binds.is_empty() {
                inputs.insert(input.name.clone(), binds);
            }
        }
        Self {
            mode: group.mode.clone(),
            inputs,
            settings: group
                .settings
                .iter()
                .map(|(k, v)| (k.clone(), Setting::parse(v)))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests;
