use super::*;
use crate::layout::{Layout, Setting, SourceMap};
use crate::pad::Touch;

fn layout_engine(source: &str, mode: &str, settings: &[(&str, f64)]) -> Engine {
    let mut layout = Layout {
        name: "test".into(),
        ..Layout::default()
    };
    let map = SourceMap {
        mode: mode.into(),
        settings: settings
            .iter()
            .map(|(k, v)| (k.to_string(), Setting::Number(*v)))
            .collect(),
        ..SourceMap::default()
    };
    layout.sources.insert(source.into(), map);
    let mut e = Engine::new(layout.to_config());
    e.set_frame_seconds(0.01);
    e
}

fn right_pad(x: f32, y: f32) -> PadState {
    PadState {
        right_pad: Touch {
            touched: true,
            x,
            y,
        },
        ..PadState::default()
    }
}

fn right_stick(x: f32, y: f32) -> PadState {
    PadState {
        right_stick: Stick { x, y },
        ..PadState::default()
    }
}

fn swipe(e: &mut Engine, from: (f32, f32), to: (f32, f32)) -> (f32, f32) {
    e.update(&right_pad(from.0, from.1));
    e.update(&right_pad(to.0, to.1));
    e.output().mouse
}

fn close(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
}

#[test]
fn rotation_turns_clockwise() {
    let mut e = layout_engine("right_trackpad", "absolute_mouse", &[("rotation", 90.0)]);
    // Swipe up becomes mouse right.
    let moved = swipe(&mut e, (0.0, 0.0), (0.0, 0.1));
    assert!(close(moved, (0.1 * PAD_PIXELS, 0.0)), "{moved:?}");
}

#[test]
fn inversion_flips_axes() {
    let settings = [("invert_x", 1.0), ("invert_y", 1.0)];
    let mut e = layout_engine("right_trackpad", "absolute_mouse", &settings);
    let moved = swipe(&mut e, (0.0, 0.0), (0.1, 0.1));
    let px = 0.1 * PAD_PIXELS;
    assert!(close(moved, (-px, px)), "{moved:?}");
}

#[test]
fn vertical_scale_is_percent() {
    let settings = [("sensitivity_vert_scale", 50.0)];
    let mut e = layout_engine("right_trackpad", "absolute_mouse", &settings);
    let moved = swipe(&mut e, (0.0, 0.0), (0.1, 0.1));
    let px = 0.1 * PAD_PIXELS;
    assert!(close(moved, (px, -px / 2.0)), "{moved:?}");
}

#[test]
fn acceleration_boosts_fast_swipes() {
    let plain = layout_engine("right_trackpad", "absolute_mouse", &[]);
    let fast = layout_engine("right_trackpad", "absolute_mouse", &[("acceleration", 3.0)]);
    let (mut plain, mut fast) = (plain, fast);
    // 0.002 per 10 ms: slow.
    let slow_plain = swipe(&mut plain, (0.0, 0.0), (0.002, 0.0)).0;
    let slow_fast = swipe(&mut fast, (0.0, 0.0), (0.002, 0.0)).0;
    assert!((slow_fast / slow_plain - 1.0).abs() < 0.1, "{slow_fast}");
    let quick_plain = swipe(&mut plain, (0.0, 0.0), (0.2, 0.0)).0;
    let quick_fast = swipe(&mut fast, (0.0, 0.0), (0.2, 0.0)).0;
    // High level triples at full speed.
    assert!(
        (quick_fast / quick_plain - 3.0).abs() < 1e-3,
        "{quick_fast}"
    );
}

#[test]
fn stick_mouse_honours_inversion() {
    let mut e = layout_engine("right_joystick", "joystick_mouse", &[("invert_x", 1.0)]);
    e.update(&right_stick(1.0, 0.0));
    assert!(e.output().mouse.0 < 0.0, "{:?}", e.output().mouse);
}

#[test]
fn joystick_mouse_can_output_a_stick() {
    let mut e = layout_engine(
        "right_joystick",
        "joystick_mouse",
        &[("output_joystick", 0.0)],
    );
    e.update(&right_stick(0.0, 0.5));
    assert_eq!(e.output().mouse, (0.0, 0.0));
    assert_eq!(e.output().pad.left_stick, Stick { x: 0.0, y: 0.5 });
}

#[test]
fn output_joystick_uses_steam_numbers() {
    let mut e = layout_engine(
        "right_trackpad",
        "joystick_move",
        &[("output_joystick", 1.0)],
    );
    e.update(&right_pad(0.0, 1.0));
    assert_eq!(e.output().pad.right_stick, Stick { x: 0.0, y: 1.0 });
    let mut e = layout_engine("joystick", "joystick_move", &[("output_joystick", 2.0)]);
    e.update(&PadState {
        left_stick: Stick { x: 1.0, y: 0.0 },
        ..PadState::default()
    });
    assert!(e.output().mouse.0 > 0.0);
    assert_eq!(e.output().pad.left_stick, Stick::default());
}

#[test]
fn mouse_joystick_deflects_then_centres() {
    let mut e = layout_engine("right_trackpad", "mouse_joystick", &[]);
    e.update(&right_pad(0.0, 0.0));
    // 2 units per second.
    let mut x = 0.0;
    for _ in 0..20 {
        x += 0.02;
        e.update(&right_pad(x, 0.0));
    }
    let held = e.output().pad.right_stick;
    let want = 2.0 / MOUSE_JOYSTICK_SPEED;
    assert!((held.x - want).abs() < 0.01, "{held:?}");
    assert!(e.output().mouse == (0.0, 0.0));
    // Finger rests: stick returns.
    for _ in 0..20 {
        e.update(&right_pad(x, 0.0));
    }
    assert!(e.output().pad.right_stick.x.abs() < 0.01);
    e.update(&right_pad(x, 0.0));
    e.update(&PadState::default());
    assert_eq!(e.output().pad.right_stick, Stick::default());
}

#[test]
fn mouse_joystick_clamps_fast_swipes() {
    let mut e = layout_engine(
        "right_trackpad",
        "mouse_joystick",
        &[("output_joystick", 0.0)],
    );
    // 0.1 per 10 ms: 10 units/s.
    let mut x = -1.0;
    e.update(&right_pad(x, 0.0));
    for _ in 0..20 {
        x += 0.1;
        e.update(&right_pad(x, 0.0));
    }
    let left = e.output().pad.left_stick;
    assert!(left.x > 0.99 && left.x <= 1.0, "{left:?}");
    assert_eq!(e.output().pad.right_stick, Stick::default());
}

#[test]
fn camera_stick_applies_curve() {
    let mut e = layout_engine(
        "right_joystick",
        "joystick_camera",
        &[("curve_exponent", 3.0)],
    );
    e.update(&right_stick(0.5, 0.0));
    let x = e.output().pad.right_stick.x;
    assert!((x - 0.25).abs() < 1e-4, "{x}");
}

#[test]
fn camera_stick_can_drive_mouse() {
    let mut e = layout_engine(
        "right_joystick",
        "joystick_camera",
        &[("output_joystick", 2.0)],
    );
    e.update(&right_stick(1.0, 0.0));
    let dx = e.output().mouse.0;
    assert!((dx - STICK_PIXELS_PER_SECOND * 0.01).abs() < 1e-3, "{dx}");
}

#[test]
fn camera_pad_springs_back_slowly() {
    let swipe_then_lift = |smooth: f64| {
        let mut e = layout_engine(
            "right_trackpad",
            "joystick_camera",
            &[("joystick_smoothing", smooth)],
        );
        e.update(&right_pad(0.0, 0.0));
        let mut x = 0.0;
        for _ in 0..20 {
            x += 0.02;
            e.update(&right_pad(x, 0.0));
        }
        e.update(&PadState::default());
        e.output().pad.right_stick.x
    };
    assert_eq!(swipe_then_lift(0.0), 0.0);
    assert!(swipe_then_lift(1.0) > 0.1);
}
