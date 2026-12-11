//! Print controller input, optionally mapped.
//!
//! Usage: probe [config.vdf [set]]

use std::time::Duration;

use aurelia_input::device::{Change, Controllers};
use aurelia_input::{ControllerConfig, Engine, PadState};

fn main() {
    let mut args = std::env::args().skip(1);
    let mut mapped = args.next().map(|path| {
        let text = std::fs::read_to_string(&path).expect("read config");
        let config = ControllerConfig::parse(&text).expect("parse config");
        let mut engine = Engine::new(config);
        if let Some(set) = args.next() {
            let handle = engine.action_set_handle(&set).expect("unknown set");
            engine.activate_set(handle);
        }
        engine
    });
    let names = mapped.as_ref().map(action_names).unwrap_or_default();

    let mut pads = Controllers::init().expect("SDL init");
    let mut last: Vec<(u32, PadState)> = Vec::new();
    let mut last_actions = String::new();
    println!("waiting for controllers, Ctrl+C quits");
    loop {
        for change in pads.update() {
            match change {
                Change::Added(c) => println!(
                    "+ {} {:04x}:{:04x} id {}",
                    c.name, c.vendor, c.product, c.id
                ),
                Change::Removed(id) => println!("- id {id}"),
            }
        }
        let ids: Vec<u32> = pads.list().map(|c| c.id).collect();
        last.retain(|(id, _)| ids.contains(id));
        for id in ids {
            let Some(pad) = pads.state(id) else { continue };
            let seen = last.iter_mut().find(|(i, _)| *i == id);
            if seen.as_ref().is_some_and(|(_, p)| p == &pad) {
                continue;
            }
            println!("{id}: {pad:?}");
            match seen {
                Some(slot) => slot.1 = pad,
                None => last.push((id, pad)),
            }
            if let Some(engine) = mapped.as_mut() {
                engine.update(&pad);
                let now = fired(engine, &names);
                if now != last_actions {
                    println!("  actions: {now}");
                    last_actions = now;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }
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
        if data.x != 0.0 || data.y != 0.0 {
            out.push(format!("{name}({:.2},{:.2})", data.x, data.y));
        }
    }
    out.join(" ")
}
