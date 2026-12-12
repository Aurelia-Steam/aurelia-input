//! Action sets, layers and action state.

mod emulate;
mod source;

/// Is a layout input held?
pub fn input_pressed(pad: &PadState, source: &str, input: &str) -> bool {
    source::pressed(pad, source, input)
}

pub use emulate::{
    CLICK_HAPTIC_INTENSITY, HAPTIC_TICK_DISTANCE, Haptic, MOUSE_JOYSTICK_SPEED, Output, PAD_PIXELS,
    PadSide, SCROLL_STEP, STICK_MOUSE_DEADZONE, STICK_PIXELS_PER_SECOND, TickDistance, Tuning,
};

use std::collections::HashMap;

use crate::binding::Command;
use crate::config::{ControllerConfig, Group, Preset};
use crate::manifest::ActionSet;
use crate::pad::PadState;

/// Action set or layer handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SetHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DigitalHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AnalogHandle(pub u64);

/// EInputSourceMode, same numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum SourceMode {
    #[default]
    None = 0,
    Dpad,
    Buttons,
    FourButtons,
    AbsoluteMouse,
    RelativeMouse,
    JoystickMove,
    JoystickMouse,
    JoystickCamera,
    ScrollWheel,
    Trigger,
    TouchMenu,
    MouseJoystick,
    MouseRegion,
    RadialMenu,
    SingleButton,
    Switches,
}

impl SourceMode {
    /// From a group's mode name.
    pub fn from_mode(mode: &str) -> Self {
        match mode {
            "dpad" => Self::Dpad,
            "buttons" => Self::Buttons,
            "four_buttons" => Self::FourButtons,
            "absolute_mouse" => Self::AbsoluteMouse,
            "relative_mouse" => Self::RelativeMouse,
            "joystick_move" => Self::JoystickMove,
            "joystick_mouse" => Self::JoystickMouse,
            "joystick_camera" => Self::JoystickCamera,
            "scrollwheel" => Self::ScrollWheel,
            "trigger" => Self::Trigger,
            "touch_menu" => Self::TouchMenu,
            "mouse_joystick" => Self::MouseJoystick,
            "mouse_region" => Self::MouseRegion,
            "radial_menu" => Self::RadialMenu,
            "single_button" => Self::SingleButton,
            "switches" => Self::Switches,
            _ => Self::None,
        }
    }
}

/// InputDigitalActionData_t contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DigitalData {
    pub state: bool,
    pub active: bool,
}

/// InputAnalogActionData_t contents.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AnalogData {
    pub mode: SourceMode,
    pub x: f32,
    pub y: f32,
    pub active: bool,
}

/// Assumed update rate, 125 Hz.
const DEFAULT_FRAME_SECONDS: f32 = 0.008;

/// Steam Input state for one controller.
#[derive(Debug, Clone)]
pub struct Engine {
    config: ControllerConfig,
    /// Sets, then layers; handle is index+1.
    sets: Vec<String>,
    set_count: usize,
    digital_names: Vec<String>,
    analog_names: Vec<String>,
    current: SetHandle,
    layers: Vec<SetHandle>,
    digital: Vec<DigitalData>,
    analog: Vec<AnalogData>,
    /// Emulated devices, last update.
    output: Output,
    /// Last pad, for deltas.
    prev: PadState,
    /// Wheel bindings held last frame.
    held_wheel: emulate::Held,
    carry: emulate::Carry,
    /// Time per update.
    frame_seconds: f32,
    tuning: Tuning,
}

impl Engine {
    pub fn new(config: ControllerConfig) -> Self {
        let manifest = &config.manifest;
        let mut sets: Vec<String> = manifest.sets.iter().map(|s| s.name.clone()).collect();
        let set_count = sets.len();
        sets.extend(manifest.layers.iter().map(|l| l.actions.name.clone()));
        let bodies = manifest
            .sets
            .iter()
            .chain(manifest.layers.iter().map(|l| &l.actions));
        let mut digital_names = Vec::new();
        let mut analog_names = Vec::new();
        for body in bodies {
            for d in &body.digital {
                push_unique(&mut digital_names, &d.name);
            }
            for a in &body.analog {
                push_unique(&mut analog_names, &a.name);
            }
        }
        let digital = vec![DigitalData::default(); digital_names.len()];
        let analog = vec![AnalogData::default(); analog_names.len()];
        Self {
            config,
            sets,
            set_count,
            digital_names,
            analog_names,
            // First set until the game picks.
            current: SetHandle(1),
            layers: Vec::new(),
            digital,
            analog,
            output: Output::default(),
            prev: PadState::default(),
            held_wheel: Vec::new(),
            carry: emulate::Carry::default(),
            frame_seconds: DEFAULT_FRAME_SECONDS,
            tuning: Tuning::default(),
        }
    }

    pub fn config(&self) -> &ControllerConfig {
        &self.config
    }

    pub fn action_set_handle(&self, name: &str) -> Option<SetHandle> {
        index_of(&self.sets, name).map(|i| SetHandle(i as u64 + 1))
    }

    pub fn digital_action_handle(&self, name: &str) -> Option<DigitalHandle> {
        index_of(&self.digital_names, name).map(|i| DigitalHandle(i as u64 + 1))
    }

    pub fn analog_action_handle(&self, name: &str) -> Option<AnalogHandle> {
        index_of(&self.analog_names, name).map(|i| AnalogHandle(i as u64 + 1))
    }

    fn is_set(&self, handle: SetHandle) -> bool {
        (1..=self.set_count as u64).contains(&handle.0)
    }

    fn is_layer(&self, handle: SetHandle) -> bool {
        handle.0 > self.set_count as u64 && handle.0 <= self.sets.len() as u64
    }

    /// Switch set; layers stay.
    pub fn activate_set(&mut self, handle: SetHandle) -> bool {
        let ok = self.is_set(handle);
        if ok {
            self.current = handle;
        }
        ok
    }

    pub fn current_set(&self) -> Option<SetHandle> {
        self.is_set(self.current).then_some(self.current)
    }

    pub fn activate_layer(&mut self, handle: SetHandle) -> bool {
        let ok = self.is_layer(handle);
        if ok && !self.layers.contains(&handle) {
            self.layers.push(handle);
        }
        ok
    }

    pub fn deactivate_layer(&mut self, handle: SetHandle) -> bool {
        let before = self.layers.len();
        self.layers.retain(|&l| l != handle);
        self.layers.len() != before
    }

    pub fn deactivate_all_layers(&mut self) {
        self.layers.clear();
    }

    /// Active layers, oldest first.
    pub fn active_layers(&self) -> &[SetHandle] {
        &self.layers
    }

    pub fn digital(&self, handle: DigitalHandle) -> DigitalData {
        slot(&self.digital, handle.0).copied().unwrap_or_default()
    }

    pub fn analog(&self, handle: AnalogHandle) -> AnalogData {
        slot(&self.analog, handle.0).copied().unwrap_or_default()
    }

    /// Emulated devices, last update.
    pub fn output(&self) -> &Output {
        &self.output
    }

    /// Seconds between updates, for speeds.
    /// Feel knobs for emulation.
    pub fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning;
    }

    pub fn tuning(&self) -> &Tuning {
        &self.tuning
    }

    pub fn set_frame_seconds(&mut self, seconds: f32) {
        self.frame_seconds = seconds.max(0.0);
    }

    fn body(&self, handle: SetHandle) -> Option<&ActionSet> {
        let name = self
            .sets
            .get(usize::try_from(handle.0).ok()?.checked_sub(1)?)?;
        let manifest = &self.config.manifest;
        if self.is_set(handle) {
            manifest.set(name)
        } else {
            manifest.layer(name).map(|l| &l.actions)
        }
    }

    /// Evaluate one frame of input.
    pub fn update(&mut self, pad: &PadState) {
        self.digital.fill(DigitalData::default());
        self.analog.fill(AnalogData::default());
        self.output = Output::default();
        let mut held = emulate::Held::new();
        let contexts: Vec<SetHandle> = self
            .current_set()
            .into_iter()
            .chain(self.layers.iter().copied())
            .collect();

        // Actions of active sets are active.
        let mut live_digital = Vec::new();
        let mut live_analog = Vec::new();
        for body in contexts.iter().filter_map(|&ctx| self.body(ctx)) {
            live_digital.extend(
                body.digital
                    .iter()
                    .filter_map(|d| index_of(&self.digital_names, &d.name)),
            );
            live_analog.extend(
                body.analog
                    .iter()
                    .filter_map(|a| index_of(&self.analog_names, &a.name)),
            );
        }
        for i in live_digital {
            self.digital[i].active = true;
        }
        for i in live_analog {
            self.analog[i].active = true;
        }

        // No sets: first preset only.
        let presets: Vec<(&str, &Preset)> = if contexts.is_empty() {
            self.config
                .presets
                .iter()
                .take(1)
                .map(|p| ("", p))
                .collect()
        } else {
            contexts
                .iter()
                .filter_map(|ctx| {
                    let name = self.sets[ctx.0 as usize - 1].as_str();
                    self.config.preset(name).map(|p| (name, p))
                })
                .collect()
        };

        // Later layers override per source.
        let mut sources: HashMap<&str, (u32, &str)> = HashMap::new();
        for (name, preset) in presets {
            for s in preset.sources.iter().filter(|s| s.active && !s.modeshift) {
                sources.insert(&s.source, (s.group, name));
            }
        }

        for (source_name, (group_id, ctx_name)) in sources {
            let Some(group) = self.config.group(group_id) else {
                continue;
            };
            let frame = emulate::Frame {
                pad,
                prev: &self.prev,
                seconds: self.frame_seconds,
                tuning: &self.tuning,
            };
            emulate::apply(
                &mut self.output,
                &mut held,
                &mut self.carry,
                &frame,
                source_name,
                group,
            );
            eval_digital(
                &self.digital_names,
                &mut self.digital,
                pad,
                source_name,
                group,
            );
            eval_analog(
                &self.analog_names,
                &mut self.analog,
                pad,
                (source_name, group),
                ctx_name,
            );
        }

        // Wheel ticks on press only.
        self.output.wheel += held
            .iter()
            .filter(|h| !self.held_wheel.contains(h))
            .map(|(_, dir)| dir)
            .sum::<i32>();
        self.held_wheel = held;
        self.prev = *pad;
    }
}

fn eval_digital(
    names: &[String],
    states: &mut [DigitalData],
    pad: &PadState,
    source_name: &str,
    group: &Group,
) {
    for input in &group.inputs {
        if !source::pressed_in(pad, source_name, &input.name, group) {
            continue;
        }
        let full = input.activators.iter().filter(|a| a.kind.is_press());
        for binding in full.flat_map(|a| &a.bindings) {
            let Command::GameAction { action, .. } = &binding.command else {
                continue;
            };
            if let Some(i) = index_of(names, action) {
                let slot = &mut states[i];
                slot.state |= slot.active;
            }
        }
    }
}

/// Source and its group.
type Bound<'a> = (&'a str, &'a Group);

fn eval_analog(
    names: &[String],
    states: &mut [AnalogData],
    pad: &PadState,
    (source_name, group): Bound<'_>,
    ctx: &str,
) {
    let action = group
        .game_actions
        .iter()
        .find(|(set, _)| set.eq_ignore_ascii_case(ctx))
        .or_else(|| group.game_actions.first())
        .map(|(_, action)| action);
    let Some(i) = action.and_then(|a| index_of(names, a)) else {
        return;
    };
    let Some((x, y)) = source::analog(pad, source_name, group) else {
        return;
    };
    let slot = &mut states[i];
    if !slot.active {
        return;
    }
    // Strongest source wins per action.
    if x.hypot(y) >= slot.x.hypot(slot.y) {
        *slot = AnalogData {
            mode: SourceMode::from_mode(&group.mode),
            x,
            y,
            active: true,
        };
    }
}

fn push_unique(names: &mut Vec<String>, name: &str) {
    if index_of(names, name).is_none() {
        names.push(name.to_string());
    }
}

fn index_of(names: &[String], name: &str) -> Option<usize> {
    names.iter().position(|n| n.eq_ignore_ascii_case(name))
}

fn slot<T>(items: &[T], handle: u64) -> Option<&T> {
    items.get(usize::try_from(handle).ok()?.checked_sub(1)?)
}

#[cfg(test)]
mod tests;
