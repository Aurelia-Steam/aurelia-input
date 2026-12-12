use super::super::*;

const FRAME: f32 = 0.01;

fn run(switch: &mut ModeSwitch, pad: &PadState, frames: usize) -> Vec<(bool, Option<Mode>)> {
    (0..frames)
        .map(|_| {
            let (out, switched) = switch.update(pad, FRAME);
            (out.pressed(Button::Start), switched)
        })
        .collect()
}

#[test]
fn long_press_toggles_once() {
    let mut switch = ModeSwitch::new(Mode::Gamepad);
    let held = PadState::default().with(Button::Start);
    let frames = run(&mut switch, &held, 150);
    let switches: Vec<Mode> = frames.iter().filter_map(|f| f.1).collect();
    assert_eq!(switches, [Mode::Desktop]);
    assert!(frames.iter().all(|f| !f.0), "start leaked while held");
    // Release after long press: no tap.
    let after = run(&mut switch, &PadState::default(), 10);
    assert!(after.iter().all(|f| !f.0));
    assert_eq!(switch.mode(), Mode::Desktop);
}

#[test]
fn short_press_taps_start_on_release() {
    let mut switch = ModeSwitch::new(Mode::Gamepad);
    let held = PadState::default().with(Button::Start);
    let during = run(&mut switch, &held, 20);
    assert!(during.iter().all(|f| !f.0));
    let after = run(&mut switch, &PadState::default(), 10);
    let taps = after.iter().filter(|f| f.0).count();
    assert_eq!(taps, (TAP_SECONDS / FRAME).round() as usize);
    assert_eq!(switch.mode(), Mode::Gamepad);
}

#[test]
fn second_long_press_toggles_back() {
    let mut switch = ModeSwitch::new(Mode::Gamepad);
    let held = PadState::default().with(Button::Start);
    run(&mut switch, &held, 120);
    run(&mut switch, &PadState::default(), 2);
    run(&mut switch, &held, 120);
    assert_eq!(switch.mode(), Mode::Gamepad);
}

#[test]
fn other_buttons_pass_through() {
    let mut switch = ModeSwitch::new(Mode::Gamepad);
    let pad = PadState::default().with(Button::A);
    let (out, _) = switch.update(&pad, FRAME);
    assert!(out.pressed(Button::A));
}
