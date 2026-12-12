use super::*;
use crate::pad::{Button, Touch};

const DESKTOP: &str = include_str!("fixtures/desktop.vdf");

fn desktop() -> Engine {
    Engine::new(ControllerConfig::parse(DESKTOP).unwrap())
}

fn touching(x: f32, y: f32) -> PadState {
    PadState {
        right_pad: Touch {
            touched: true,
            x,
            y,
        },
        ..PadState::default()
    }
}

#[test]
fn key_press_holds_key() {
    let mut e = desktop();
    e.update(&PadState::default().with(Button::A));
    assert_eq!(e.output().keys, ["SPACE"]);
    e.update(&PadState::default());
    assert!(e.output().keys.is_empty());
}

#[test]
fn wheel_ticks_once_per_press() {
    let mut e = desktop();
    let held = PadState::default().with(Button::B);
    e.update(&held);
    assert_eq!(e.output().wheel, 1);
    e.update(&held);
    assert_eq!(e.output().wheel, 0);
    e.update(&PadState::default());
    e.update(&held);
    assert_eq!(e.output().wheel, 1);
}

#[test]
fn trackpad_moves_mouse_by_delta() {
    let mut e = desktop();
    e.update(&touching(0.0, 0.0));
    // First touch only anchors.
    assert_eq!(e.output().mouse, (0.0, 0.0));
    e.update(&touching(0.1, 0.1));
    let (dx, dy) = e.output().mouse;
    let expected = 0.1 * PAD_PIXELS * 2.0;
    assert!((dx - expected).abs() < 1e-3, "{dx}");
    assert!((dy + expected).abs() < 1e-3, "{dy}");
}

#[test]
fn trackpad_click_is_left_button() {
    let mut e = desktop();
    e.update(&touching(0.0, 0.0).with(Button::RightPadClick));
    assert_eq!(e.output().mouse_buttons, ["LEFT"]);
}

#[test]
fn stick_mouse_scales_with_frame_time() {
    let mut e = desktop();
    e.set_frame_seconds(0.5);
    let pad = PadState {
        left_stick: Stick { x: 1.0, y: 0.0 },
        ..PadState::default()
    };
    e.update(&pad);
    let (dx, dy) = e.output().mouse;
    assert!((dx - STICK_PIXELS_PER_SECOND * 0.5).abs() < 1e-3, "{dx}");
    assert_eq!(dy, 0.0);
}

#[test]
fn stick_mouse_has_deadzone() {
    let mut e = desktop();
    e.set_frame_seconds(1.0);
    let pad = |x| PadState {
        left_stick: Stick { x, y: 0.0 },
        ..PadState::default()
    };
    e.update(&pad(STICK_MOUSE_DEADZONE));
    assert_eq!(e.output().mouse, (0.0, 0.0));
    e.update(&pad(0.5));
    let expected = (0.5 - STICK_MOUSE_DEADZONE) / (1.0 - STICK_MOUSE_DEADZONE);
    let dx = e.output().mouse.0 / STICK_PIXELS_PER_SECOND;
    assert!((dx - expected).abs() < 1e-4, "{dx}");
}

#[test]
fn trackpad_ticks_haptics_by_distance() {
    let mut e = desktop();
    e.update(&touching(0.0, 0.0));
    let step = HAPTIC_TICK_DISTANCE * 0.6;
    e.update(&touching(step, 0.0));
    assert!(e.output().haptics.is_empty());
    e.update(&touching(step * 2.0, 0.0));
    let tick = Haptic {
        side: PadSide::Right,
        intensity: 2,
    };
    assert_eq!(e.output().haptics, [tick]);
}

#[test]
fn lifting_finger_resets_haptic_travel() {
    let mut e = desktop();
    let step = HAPTIC_TICK_DISTANCE * 0.6;
    e.update(&touching(0.0, 0.0));
    e.update(&touching(step, 0.0));
    e.update(&PadState::default());
    e.update(&touching(0.0, 0.0));
    e.update(&touching(step, 0.0));
    assert!(e.output().haptics.is_empty());
}

#[test]
fn trackpad_click_pulses_down_and_up() {
    let mut e = desktop();
    let click = Haptic {
        side: PadSide::Right,
        intensity: CLICK_HAPTIC_INTENSITY,
    };
    let pressed = touching(0.0, 0.0).with(Button::RightPadClick);
    e.update(&pressed);
    assert_eq!(e.output().haptics, [click]);
    e.update(&pressed);
    assert!(e.output().haptics.is_empty());
    // Release pulses too.
    e.update(&touching(0.0, 0.0));
    assert_eq!(e.output().haptics, [click]);
}

#[test]
fn soft_press_click_is_left_button() {
    let mut e =
        Engine::new(ControllerConfig::parse(&DESKTOP.replace("Full_Press", "Soft_Press")).unwrap());
    e.update(&touching(0.0, 0.0).with(Button::RightPadClick));
    assert_eq!(e.output().mouse_buttons, ["LEFT"]);
}

#[test]
fn click_resets_travel() {
    let mut e = desktop();
    let near = HAPTIC_TICK_DISTANCE * 0.9;
    e.update(&touching(0.0, 0.0));
    e.update(&touching(near, 0.0));
    // Click plus small shift: click only.
    e.update(&touching(near + HAPTIC_TICK_DISTANCE * 0.2, 0.0).with(Button::RightPadClick));
    let intensities: Vec<u8> = e.output().haptics.iter().map(|h| h.intensity).collect();
    assert_eq!(intensities, [CLICK_HAPTIC_INTENSITY]);
}

fn left_at(angle: f32) -> PadState {
    PadState {
        left_pad: Touch {
            touched: true,
            x: 0.8 * angle.cos(),
            y: 0.8 * angle.sin(),
        },
        ..PadState::default()
    }
}

#[test]
fn scrollwheel_steps_and_ticks() {
    let mut e = desktop();
    e.update(&left_at(0.0));
    // Clockwise, just past one step.
    e.update(&left_at(-SCROLL_STEP * 1.1));
    assert_eq!(e.output().wheel, -1);
    let tick = Haptic {
        side: PadSide::Left,
        intensity: 2,
    };
    assert_eq!(e.output().haptics, [tick]);
    // Back counterclockwise two steps.
    e.update(&left_at(SCROLL_STEP * 1.2));
    assert_eq!(e.output().wheel, 2);
}

#[test]
fn scrollwheel_ignores_centre_and_wraps() {
    let mut e = desktop();
    let mut centre = left_at(0.0);
    centre.left_pad.x = 0.05;
    e.update(&centre);
    e.update(&left_at(-SCROLL_STEP * 2.0));
    assert_eq!(e.output().wheel, 0);
    // Crossing pi must not jump.
    e.update(&left_at(3.1));
    e.update(&left_at(-3.1));
    assert_eq!(e.output().wheel, 0);
}

/// Desktop config, scrollwheel settings added.
fn scroll_engine(settings: &str) -> Engine {
    let text = DESKTOP.replacen(
        "\"mode\"\t\t\"scrollwheel\"",
        &format!("\"mode\"\t\t\"scrollwheel\"\n\t\t\"settings\"\n\t\t{{\n{settings}\n\t\t}}"),
        1,
    );
    Engine::new(ControllerConfig::parse(&text).unwrap())
}

#[test]
fn scrollwheel_invert_and_step() {
    let mut e = scroll_engine("\"scroll_invert\" \"1\"\n\"scroll_step_degrees\" \"30\"");
    e.update(&left_at(0.0));
    // Default step would scroll; 30° not.
    e.update(&left_at(-SCROLL_STEP * 1.1));
    assert_eq!(e.output().wheel, 0);
    e.update(&left_at(-35f32.to_radians()));
    // Clockwise, inverted: up.
    assert_eq!(e.output().wheel, 1);
}

#[test]
fn tuning_overrides_deadzone() {
    let mut e = desktop();
    e.set_frame_seconds(1.0);
    e.set_tuning(Tuning {
        stick_mouse_deadzone: 0.6,
        ..Tuning::default()
    });
    e.update(&PadState {
        left_stick: Stick { x: 0.5, y: 0.0 },
        ..PadState::default()
    });
    assert_eq!(e.output().mouse, (0.0, 0.0));
}
