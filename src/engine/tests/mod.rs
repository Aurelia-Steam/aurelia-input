mod analog;
mod desktop;
mod digital;
mod emulate;
mod handles;
mod mouse_modes;
mod sets;
mod source;

use super::*;
use crate::pad::Stick;

const FLIGHT: &str = include_str!("fixtures/flight.vdf");

fn engine() -> Engine {
    Engine::new(ControllerConfig::parse(FLIGHT).unwrap())
}

fn set(e: &Engine, name: &str) -> SetHandle {
    e.action_set_handle(name).unwrap()
}

fn digital(e: &Engine, name: &str) -> DigitalData {
    e.digital(e.digital_action_handle(name).unwrap())
}

fn analog(e: &Engine, name: &str) -> AnalogData {
    e.analog(e.analog_action_handle(name).unwrap())
}
