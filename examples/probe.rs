//! Print controller input, optionally mapped.
//!
//! Usage: probe [--motion] [--virtual] [config.vdf [set]]

use std::time::Duration;

use aurelia_input::device::{Change, Controllers};
use aurelia_input::output::is_virtual;
use aurelia_input::{ControllerConfig, Engine, PadState, Stick, Touch};

/// Print resolution for analog values.
const STEP: f32 = 0.1;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let show_motion = args.iter().any(|a| a == "--motion");
    let want_virtual = args.iter().any(|a| a == "--virtual");
    args.retain(|a| !a.starts_with("--"));
    let mut virtual_pad = want_virtual.then(open_virtual).flatten();
    let mut mapped = args.first().map(|path| {
        let text = std::fs::read_to_string(path).expect("read config");
        let config = ControllerConfig::parse(&text).expect("parse config");
        let mut engine = Engine::new(config);
        if let Some(set) = args.get(1) {
            let handle = engine.action_set_handle(set).expect("unknown set");
            engine.activate_set(handle);
        }
        engine
    });
    let names = mapped.as_ref().map(action_names).unwrap_or_default();

    let mut pads = Controllers::init().expect("SDL init");
    let mut last: Vec<(u32, String)> = Vec::new();
    let mut last_actions = String::new();
    println!("waiting for controllers, Ctrl+C quits");
    loop {
        for change in pads.update() {
            match change {
                Change::Added(c) if is_virtual(c.vendor, c.product, c.version) => {
                    println!("  (own virtual pad, id {}, ignored)", c.id);
                }
                Change::Added(c) => {
                    println!(
                        "+ {} {:04x}:{:04x} id {} touchpads {} motion {}",
                        c.name, c.vendor, c.product, c.id, c.touchpads, c.motion
                    );
                    pads.rumble(c.id, 0.5, 0.5, 200);
                }
                Change::Removed(id) => println!("- id {id}"),
            }
        }
        let ids: Vec<u32> = pads
            .list()
            .filter(|c| !is_virtual(c.vendor, c.product, c.version))
            .map(|c| c.id)
            .collect();
        last.retain(|(id, _)| ids.contains(id));
        for id in ids {
            let Some(pad) = pads.state(id) else { continue };
            if let Some(engine) = mapped.as_mut() {
                engine.update(&pad);
            }
            if let Some(out) = virtual_pad.as_mut() {
                let frame = mapped.as_ref().map_or(pad, |e| *e.output());
                send(out, &frame);
            }
            let line = describe(&pad, &pads.raw_buttons(id), show_motion);
            let seen = last.iter_mut().find(|(i, _)| *i == id);
            if seen.as_ref().is_some_and(|(_, l)| *l == line) {
                continue;
            }
            println!("{id}: {line}");
            match seen {
                Some(slot) => slot.1 = line,
                None => last.push((id, line)),
            }
            if let Some(engine) = mapped.as_ref() {
                let now = fired(engine, &names);
                if now != last_actions {
                    println!("   actions: {now}");
                    last_actions = now;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}

#[cfg(all(feature = "uinput", target_os = "linux"))]
type Virtual = aurelia_input::output::VirtualPad;
#[cfg(not(all(feature = "uinput", target_os = "linux")))]
type Virtual = ();

#[cfg(all(feature = "uinput", target_os = "linux"))]
fn open_virtual() -> Option<Virtual> {
    match Virtual::create() {
        Ok(pad) => {
            println!("virtual pad created");
            Some(pad)
        }
        Err(e) => {
            eprintln!("virtual pad failed: {e}");
            None
        }
    }
}

#[cfg(not(all(feature = "uinput", target_os = "linux")))]
fn open_virtual() -> Option<Virtual> {
    eprintln!("--virtual needs the uinput feature");
    None
}

#[cfg(all(feature = "uinput", target_os = "linux"))]
fn send(out: &mut Virtual, pad: &PadState) {
    if let Err(e) = out.send(pad) {
        eprintln!("virtual pad send: {e}");
    }
}

#[cfg(not(all(feature = "uinput", target_os = "linux")))]
fn send(_: &mut Virtual, _: &PadState) {}

fn round(v: f32) -> f32 {
    let r = (v / STEP).round() * STEP;
    if r == 0.0 { 0.0 } else { r }
}

fn stick(s: Stick) -> String {
    format!("{:+.1},{:+.1}", round(s.x), round(s.y))
}

fn touch(t: Touch) -> String {
    if t.touched {
        stick(t.position())
    } else {
        "--".into()
    }
}

fn describe(pad: &PadState, raw: &[i32], show_motion: bool) -> String {
    let mut line = format!(
        "L {} R {} LT {:.1} RT {:.1} LP {} RP {} sdl{:?}",
        stick(pad.left_stick),
        stick(pad.right_stick),
        round(pad.left_trigger),
        round(pad.right_trigger),
        touch(pad.left_pad),
        touch(pad.right_pad),
        raw,
    );
    if let Some(m) = pad.motion.filter(|_| show_motion) {
        let g = m.gyro.map(round);
        line += &format!(" gyro {:+.1} {:+.1} {:+.1}", g[0], g[1], g[2]);
    }
    line
}

fn action_names(engine: &Engine) -> (Vec<String>, Vec<String>) {
    let mut digital = Vec::new();
    let mut analog = Vec::new();
    let manifest = &engine.config().manifest;
    for set in manifest
        .sets
        .iter()
        .chain(manifest.layers.iter().map(|l| &l.actions))
    {
        digital.extend(set.digital.iter().map(|d| d.name.clone()));
        analog.extend(set.analog.iter().map(|a| a.name.clone()));
    }
    digital.sort_unstable();
    digital.dedup();
    analog.sort_unstable();
    analog.dedup();
    (digital, analog)
}

fn fired(engine: &Engine, (digital, analog): &(Vec<String>, Vec<String>)) -> String {
    let mut out = Vec::new();
    for name in digital {
        let handle = engine.digital_action_handle(name);
        if handle.is_some_and(|h| engine.digital(h).state) {
            out.push(name.clone());
        }
    }
    for name in analog {
        let Some(h) = engine.analog_action_handle(name) else {
            continue;
        };
        let data = engine.analog(h);
        if round(data.x) != 0.0 || round(data.y) != 0.0 {
            out.push(format!(
                "{name}({:+.1},{:+.1})",
                round(data.x),
                round(data.y)
            ));
        }
    }
    out.join(" ")
}
