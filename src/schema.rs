//! What layouts can map.
//!
//! Launchers build editors from this.

use serde::Serialize;

use crate::layout::{Action, Layout, Setting, Trigger};
use crate::output::keys::{KEYS, MOUSE_BUTTONS};

/// Bumped when layouts change shape.
pub const SCHEMA_VERSION: u32 = 1;

/// Id plus display label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Named {
    pub id: &'static str,
    pub label: &'static str,
}

const fn named(id: &'static str, label: &'static str) -> Named {
    Named { id, label }
}

/// A physical control group.
#[derive(Debug, Clone, Serialize)]
pub struct SourceInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub modes: &'static [&'static str],
    /// Inputs every mode keeps.
    pub extra_inputs: &'static [Named],
}

/// How a source behaves.
#[derive(Debug, Clone, Serialize)]
pub struct ModeInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub inputs: &'static [Named],
    pub settings: &'static [SettingInfo],
}

/// One tunable of a mode.
#[derive(Debug, Clone, Serialize)]
pub struct SettingInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
    /// None: depends on source.
    pub default: Option<f64>,
    /// Fixed values with labels.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub choices: &'static [(f64, &'static str)],
    /// Sources it applies to; empty: all.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub sources: &'static [&'static str],
}

impl SettingInfo {
    /// Shown for this source?
    pub fn applies_to(&self, source: &str) -> bool {
        self.sources.is_empty() || self.sources.contains(&source)
    }
}

/// When a binding fires.
#[derive(Debug, Clone, Serialize)]
pub struct TriggerInfo {
    pub id: Trigger,
    pub label: &'static str,
    /// Engine evaluates it today.
    pub supported: bool,
}

/// Bindable outputs by kind.
#[derive(Debug, Clone, Serialize)]
pub struct Outputs {
    pub xinput: &'static [Named],
    pub key: Vec<&'static str>,
    pub mouse: Vec<&'static str>,
    pub wheel: &'static [Named],
}

/// Everything a layout editor needs.
#[derive(Debug, Clone, Serialize)]
pub struct Schema {
    pub version: u32,
    pub sources: &'static [SourceInfo],
    pub modes: &'static [ModeInfo],
    pub triggers: &'static [TriggerInfo],
    pub outputs: Outputs,
}

const CLICK: &[Named] = &[named("click", "Click")];

const DPAD_INPUTS: &[Named] = &[
    named("dpad_north", "Up"),
    named("dpad_east", "Right"),
    named("dpad_south", "Down"),
    named("dpad_west", "Left"),
];

const FACE_INPUTS: &[Named] = &[
    named("button_a", "South (A)"),
    named("button_b", "East (B)"),
    named("button_x", "West (X)"),
    named("button_y", "North (Y)"),
];

const SWITCH_INPUTS: &[Named] = &[
    named("button_escape", "Menu (≡)"),
    named("button_menu", "View"),
    named("left_bumper", "Left bumper"),
    named("right_bumper", "Right bumper"),
    named("button_back_left_upper", "Left upper grip"),
    named("button_back_right_upper", "Right upper grip"),
    named("button_back_left", "Left lower grip"),
    named("button_back_right", "Right lower grip"),
    named("button_capture", "Three dots (…)"),
];

const SCROLL_INPUTS: &[Named] = &[
    named("scroll_clockwise", "Turn clockwise"),
    named("scroll_counterclockwise", "Turn counter-clockwise"),
];

const STICKISH: &[&str] = &[
    "joystick_move",
    "joystick_mouse",
    "joystick_camera",
    "mouse_joystick",
    "dpad",
    "four_buttons",
];
const TRACKPAD: &[&str] = &[
    "absolute_mouse",
    "scrollwheel",
    "joystick_move",
    "joystick_mouse",
    "joystick_camera",
    "mouse_joystick",
    "dpad",
    "four_buttons",
];

/// Every source the engine reads.
pub const SOURCES: &[SourceInfo] = &[
    SourceInfo {
        id: "button_diamond",
        label: "Face buttons",
        modes: &["four_buttons", "dpad"],
        extra_inputs: &[],
    },
    SourceInfo {
        id: "dpad",
        label: "D-pad",
        modes: &["dpad", "four_buttons", "joystick_move"],
        extra_inputs: &[],
    },
    SourceInfo {
        id: "joystick",
        label: "Left stick",
        modes: STICKISH,
        extra_inputs: CLICK,
    },
    SourceInfo {
        id: "right_joystick",
        label: "Right stick",
        modes: STICKISH,
        extra_inputs: CLICK,
    },
    SourceInfo {
        id: "left_trackpad",
        label: "Left trackpad",
        modes: TRACKPAD,
        extra_inputs: CLICK,
    },
    SourceInfo {
        id: "right_trackpad",
        label: "Right trackpad",
        modes: TRACKPAD,
        extra_inputs: CLICK,
    },
    SourceInfo {
        id: "left_trigger",
        label: "Left trigger",
        modes: &["trigger"],
        extra_inputs: CLICK,
    },
    SourceInfo {
        id: "right_trigger",
        label: "Right trigger",
        modes: &["trigger"],
        extra_inputs: CLICK,
    },
    SourceInfo {
        id: "switch",
        label: "Buttons and grips",
        modes: &["switches"],
        extra_inputs: &[],
    },
];

/// Steam's output_joystick values.
const SIDE_CHOICES: &[(f64, &str)] = &[(0.0, "Left"), (1.0, "Right")];
const STICK_OR_MOUSE: &[(f64, &str)] = &[(0.0, "Left"), (1.0, "Right"), (2.0, "Mouse")];
const OFF_ON: &[(f64, &str)] = &[(0.0, "Off"), (1.0, "On")];
const CURVE_CHOICES: &[(f64, &str)] = &[
    (0.0, "Linear"),
    (1.0, "Aggressive"),
    (2.0, "Relaxed"),
    (3.0, "Wide"),
    (4.0, "Extra wide"),
];
const TRIGGER_CHOICES: &[(f64, &str)] = &[(0.0, "None"), (1.0, "Left"), (2.0, "Right")];
const HAPTIC_CHOICES: &[(f64, &str)] =
    &[(0.0, "Off"), (1.0, "Low"), (2.0, "Medium"), (3.0, "High")];

const SENSITIVITY: SettingInfo = SettingInfo {
    id: "sensitivity",
    label: "Sensitivity %",
    min: 1.0,
    max: 1000.0,
    default: Some(100.0),
    choices: &[],
    sources: &[],
};
const fn output_stick(
    choices: &'static [(f64, &'static str)],
    default: Option<f64>,
) -> SettingInfo {
    SettingInfo {
        id: "output_joystick",
        label: "Output",
        min: 0.0,
        max: (choices.len() - 1) as f64,
        default,
        choices,
        sources: &[],
    }
}
const fn toggle(id: &'static str, label: &'static str) -> SettingInfo {
    SettingInfo {
        id,
        label,
        min: 0.0,
        max: 1.0,
        default: Some(0.0),
        choices: OFF_ON,
        sources: &[],
    }
}
const fn percent(id: &'static str, label: &'static str) -> SettingInfo {
    SettingInfo {
        id,
        label,
        min: 0.0,
        max: 200.0,
        default: Some(100.0),
        choices: &[],
        sources: &[],
    }
}
/// Positive turns output clockwise.
const ROTATION: SettingInfo = SettingInfo {
    id: "rotation",
    label: "Rotation °",
    min: -180.0,
    max: 180.0,
    default: Some(0.0),
    choices: &[],
    sources: &[],
};
const ACCELERATION: SettingInfo = SettingInfo {
    id: "acceleration",
    label: "Acceleration",
    min: 0.0,
    max: 3.0,
    default: Some(0.0),
    choices: HAPTIC_CHOICES,
    sources: &[],
};
const CURVE: SettingInfo = SettingInfo {
    id: "curve_exponent",
    label: "Response curve",
    min: 0.0,
    max: 4.0,
    default: Some(0.0),
    choices: CURVE_CHOICES,
    sources: &[],
};
const INVERT_X: SettingInfo = toggle("invert_x", "Invert horizontal");
const INVERT_Y: SettingInfo = toggle("invert_y", "Invert vertical");
const VERT_SCALE: SettingInfo = percent("sensitivity_vert_scale", "Vertical scale %");
const HORIZ_SCALE: SettingInfo = percent("sensitivity_horiz_scale", "Horizontal scale %");
const INNER_DEADZONE: SettingInfo = SettingInfo {
    id: "deadzone_inner_radius",
    label: "Inner deadzone",
    min: 0.0,
    max: 32767.0,
    default: Some(0.0),
    choices: &[],
    sources: &[],
};
const OUTER_DEADZONE: SettingInfo = SettingInfo {
    id: "deadzone_outer_radius",
    label: "Outer deadzone",
    min: 0.0,
    max: 32767.0,
    default: Some(32767.0),
    choices: &[],
    sources: &[],
};
const HAPTICS: SettingInfo = SettingInfo {
    id: "haptic_intensity",
    label: "Haptic feedback",
    min: 0.0,
    max: 3.0,
    default: Some(2.0),
    choices: HAPTIC_CHOICES,
    sources: &[],
};
const TRACKPADS: &[&str] = &["left_trackpad", "right_trackpad"];
const ANALOG: &[&str] = &[
    "joystick",
    "right_joystick",
    "left_trackpad",
    "right_trackpad",
];
const PAD_HAPTICS: SettingInfo = SettingInfo {
    sources: TRACKPADS,
    ..HAPTICS
};
/// Steam default: trackpads need click.
const REQUIRES_CLICK: SettingInfo = SettingInfo {
    id: "requires_click",
    label: "Requires click",
    min: 0.0,
    max: 1.0,
    default: Some(1.0),
    choices: OFF_ON,
    sources: TRACKPADS,
};
/// Centre distance before a direction.
const DIRECTION_DEADZONE: SettingInfo = SettingInfo {
    id: "deadzone",
    label: "Deadzone",
    min: 0.0,
    max: 32767.0,
    default: Some(16384.0),
    choices: &[],
    sources: ANALOG,
};
/// Off: only the dominant direction.
const OVERLAP: SettingInfo = SettingInfo {
    id: "overlap",
    label: "Diagonals",
    min: 0.0,
    max: 1.0,
    default: Some(1.0),
    choices: OFF_ON,
    sources: ANALOG,
};
const SCROLL_DEGREES: SettingInfo = SettingInfo {
    id: "scroll_step_degrees",
    label: "Degrees per step",
    min: 1.0,
    max: 180.0,
    default: Some(15.0),
    choices: &[],
    sources: &[],
};
const SCROLL_INVERT: SettingInfo = toggle("scroll_invert", "Invert direction");

/// Every mode the engine runs.
pub const MODES: &[ModeInfo] = &[
    ModeInfo {
        id: "four_buttons",
        label: "Buttons",
        inputs: FACE_INPUTS,
        settings: &[REQUIRES_CLICK, DIRECTION_DEADZONE, PAD_HAPTICS],
    },
    ModeInfo {
        id: "dpad",
        label: "Directional pad",
        inputs: DPAD_INPUTS,
        settings: &[REQUIRES_CLICK, DIRECTION_DEADZONE, OVERLAP, PAD_HAPTICS],
    },
    ModeInfo {
        id: "switches",
        label: "Buttons",
        inputs: SWITCH_INPUTS,
        settings: &[],
    },
    ModeInfo {
        id: "joystick_move",
        label: "Joystick",
        inputs: &[],
        settings: &[
            output_stick(STICK_OR_MOUSE, None),
            INNER_DEADZONE,
            OUTER_DEADZONE,
        ],
    },
    ModeInfo {
        id: "trigger",
        label: "Trigger",
        inputs: &[named("edge", "Full pull")],
        settings: &[SettingInfo {
            id: "output_trigger",
            label: "Output trigger",
            min: 0.0,
            max: 2.0,
            default: None,
            choices: TRIGGER_CHOICES,
            sources: &[],
        }],
    },
    ModeInfo {
        id: "absolute_mouse",
        label: "Mouse",
        inputs: &[],
        settings: &[
            SENSITIVITY,
            ACCELERATION,
            ROTATION,
            INVERT_X,
            INVERT_Y,
            VERT_SCALE,
            HAPTICS,
        ],
    },
    ModeInfo {
        id: "joystick_mouse",
        label: "Joystick mouse",
        inputs: &[],
        settings: &[
            output_stick(STICK_OR_MOUSE, Some(2.0)),
            SENSITIVITY,
            CURVE,
            ROTATION,
            INVERT_X,
            INVERT_Y,
            HORIZ_SCALE,
            VERT_SCALE,
            INNER_DEADZONE,
            OUTER_DEADZONE,
        ],
    },
    ModeInfo {
        id: "mouse_joystick",
        label: "Mouse joystick",
        inputs: &[],
        settings: &[
            output_stick(SIDE_CHOICES, None),
            SENSITIVITY,
            ACCELERATION,
            ROTATION,
            INVERT_X,
            INVERT_Y,
            VERT_SCALE,
            HAPTICS,
        ],
    },
    ModeInfo {
        id: "joystick_camera",
        label: "Joystick camera",
        inputs: &[],
        settings: &[
            output_stick(STICK_OR_MOUSE, None),
            SENSITIVITY,
            CURVE,
            toggle("joystick_smoothing", "Spring return"),
            INVERT_X,
            INVERT_Y,
            VERT_SCALE,
            INNER_DEADZONE,
            OUTER_DEADZONE,
            HAPTICS,
        ],
    },
    ModeInfo {
        id: "scrollwheel",
        label: "Scroll wheel",
        inputs: SCROLL_INPUTS,
        settings: &[SCROLL_DEGREES, SCROLL_INVERT, PAD_HAPTICS],
    },
];

/// Activators; only press runs yet.
pub const TRIGGERS: &[TriggerInfo] = &[
    TriggerInfo {
        id: Trigger::Press,
        label: "Press",
        supported: true,
    },
    TriggerInfo {
        id: Trigger::Release,
        label: "Release",
        supported: false,
    },
    TriggerInfo {
        id: Trigger::LongPress,
        label: "Long press",
        supported: false,
    },
    TriggerInfo {
        id: Trigger::DoublePress,
        label: "Double press",
        supported: false,
    },
    TriggerInfo {
        id: Trigger::StartPress,
        label: "Start press",
        supported: false,
    },
];

/// Virtual Xbox pad buttons.
pub const XINPUT: &[Named] = &[
    named("a", "A"),
    named("b", "B"),
    named("x", "X"),
    named("y", "Y"),
    named("dpad_up", "D-pad up"),
    named("dpad_down", "D-pad down"),
    named("dpad_left", "D-pad left"),
    named("dpad_right", "D-pad right"),
    named("shoulder_left", "Left bumper"),
    named("shoulder_right", "Right bumper"),
    named("trigger_left", "Left trigger"),
    named("trigger_right", "Right trigger"),
    named("joystick_left", "Left stick click"),
    named("joystick_right", "Right stick click"),
    named("start", "Start"),
    named("select", "Back"),
    named("guide", "Guide"),
];

const WHEEL: &[Named] = &[
    named("SCROLL_UP", "Scroll up"),
    named("SCROLL_DOWN", "Scroll down"),
];

/// Same press, dpad and face names.
const DIRECTION_ALIASES: [(&str, &str); 4] = [
    ("dpad_north", "button_y"),
    ("dpad_east", "button_b"),
    ("dpad_south", "button_a"),
    ("dpad_west", "button_x"),
];

/// Other name for the same press.
pub fn input_alias(source: &str, input: &str) -> Option<&'static str> {
    if source.ends_with("_trigger") {
        return match input {
            "click" => Some("edge"),
            "edge" => Some("click"),
            _ => None,
        };
    }
    DIRECTION_ALIASES
        .iter()
        .find_map(|&(dpad, face)| match input {
            i if i == dpad => Some(face),
            i if i == face => Some(dpad),
            _ => None,
        })
}

/// Name input events use.
pub fn preferred_input(source: &str, input: &str) -> bool {
    if input_alias(source, input).is_none() {
        return true;
    }
    match source {
        "button_diamond" => input.starts_with("button_"),
        s if s.ends_with("_trigger") => input == "click",
        _ => input.starts_with("dpad_"),
    }
}

/// Every pressable pair, preferred names.
pub fn input_probes() -> Vec<(&'static str, &'static str)> {
    let mut out = std::collections::BTreeSet::new();
    for source in SOURCES {
        for mode in source.modes.iter().filter_map(|m| mode(m)) {
            for input in mode.inputs.iter().chain(source.extra_inputs) {
                if preferred_input(source.id, input.id) {
                    out.insert((source.id, input.id));
                }
            }
        }
    }
    out.into_iter().collect()
}

/// The full schema.
pub fn schema() -> Schema {
    Schema {
        version: SCHEMA_VERSION,
        sources: SOURCES,
        modes: MODES,
        triggers: TRIGGERS,
        outputs: Outputs {
            xinput: XINPUT,
            key: KEYS.iter().map(|(name, _)| *name).collect(),
            mouse: MOUSE_BUTTONS.iter().map(|(name, _)| *name).collect(),
            wheel: WHEEL,
        },
    }
}

pub fn source(id: &str) -> Option<&'static SourceInfo> {
    SOURCES.iter().find(|s| s.id == id)
}

pub fn mode(id: &str) -> Option<&'static ModeInfo> {
    MODES.iter().find(|m| m.id == id)
}

/// Layout check: errors block saving.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Check {
    pub errors: Vec<String>,
    /// Kept, but has no effect.
    pub warnings: Vec<String>,
}

impl Check {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Check a layout against the schema.
pub fn check(layout: &Layout) -> Check {
    let mut c = Check::default();
    if layout.name.trim().is_empty() {
        c.errors.push("layout needs a name".into());
    }
    for (source_id, map) in &layout.sources {
        let Some(source) = source(source_id) else {
            c.errors.push(format!("unknown source {source_id}"));
            continue;
        };
        let Some(mode) = mode(&map.mode) else {
            c.errors
                .push(format!("{source_id}: unknown mode {}", map.mode));
            continue;
        };
        if !source.modes.contains(&mode.id) {
            c.errors
                .push(format!("{source_id}: mode {} not allowed", mode.id));
        }
        for (input, binds) in &map.inputs {
            let known = mode.inputs.iter().chain(source.extra_inputs);
            if !known.map(|n| n.id).any(|id| id == input) {
                c.errors
                    .push(format!("{source_id}: no input {input} in {}", mode.id));
            }
            for bind in binds {
                let at = format!("{source_id}/{input}");
                if let Err(e) = check_action(&bind.action) {
                    c.errors.push(format!("{at}: {e}"));
                }
                if !TRIGGERS.iter().any(|t| t.id == bind.on && t.supported) {
                    c.warnings
                        .push(format!("{at}: {:?} not evaluated yet", bind.on));
                }
            }
        }
        for (key, value) in &map.settings {
            let Some(info) = mode.settings.iter().find(|s| s.id == key) else {
                c.warnings
                    .push(format!("{source_id}: setting {key} unused by {}", mode.id));
                continue;
            };
            let in_range = match value {
                Setting::Number(n) => (info.min..=info.max).contains(n),
                Setting::Text(_) => false,
            };
            if !in_range {
                c.errors.push(format!(
                    "{source_id}: {key} must be {}..{}",
                    info.min, info.max
                ));
            }
        }
    }
    c
}

fn check_action(action: &Action) -> Result<(), String> {
    let known = match action {
        Action::Xinput(b) => XINPUT.iter().any(|n| n.id.eq_ignore_ascii_case(b)),
        Action::Key(k) => KEYS.iter().any(|(n, _)| n.eq_ignore_ascii_case(k)),
        Action::Mouse(m) => MOUSE_BUTTONS.iter().any(|(n, _)| n.eq_ignore_ascii_case(m)),
        Action::Wheel(w) => WHEEL.iter().any(|n| n.id.eq_ignore_ascii_case(w)),
        Action::GameAction { .. } | Action::Steam(_) => true,
    };
    if known {
        Ok(())
    } else {
        Err(format!("unknown output {action:?}"))
    }
}

#[cfg(test)]
mod tests;
