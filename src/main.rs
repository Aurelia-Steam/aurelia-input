//! aurelia-input: daemon and API client.

use std::process::ExitCode;

use aurelia_input::client::Client;
use aurelia_input::daemon::{self, Options, TOPICS};
use serde_json::{Value, json};

const USAGE: &str = "\
aurelia-input: open Steam Input replacement

Usage:
  aurelia-input [run] [--no-tray]   start the daemon
  aurelia-input call METHOD [JSON]  call an API method
  aurelia-input watch [TOPIC...]    print events (default: all)
  aurelia-input --version | --help

API: JSON-RPC 2.0 over $XDG_RUNTIME_DIR/aurelia-input.sock
Docs: aurelia-input/docs/api.md";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match words.as_slice() {
        [] | ["run", ..] | ["--no-tray"] => run(&words),
        ["call", method, rest @ ..] => call(method, rest),
        ["watch", topics @ ..] => watch(topics),
        ["--version" | "-V"] => {
            println!("aurelia-input {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["--help" | "-h" | "help"] => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(format!("unknown arguments\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("aurelia-input: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(words: &[&str]) -> Result<(), String> {
    daemon::run(Options {
        tray: !words.contains(&"--no-tray"),
        ..Options::default()
    })
}

fn connect() -> Result<Client, String> {
    Client::connect().map_err(|e| format!("daemon not reachable: {e}"))
}

fn call(method: &str, rest: &[&str]) -> Result<(), String> {
    let params: Value = match rest {
        [] => json!({}),
        [text] => serde_json::from_str(text).map_err(|e| format!("params: {e}"))?,
        _ => return Err("params must be one JSON argument".into()),
    };
    let result = connect()?.call(method, params).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&result).map_err(|e| e.to_string())?;
    println!("{text}");
    Ok(())
}

fn watch(topics: &[&str]) -> Result<(), String> {
    let topics: Vec<&str> = if topics.is_empty() {
        TOPICS.to_vec()
    } else {
        topics.to_vec()
    };
    let mut client = connect()?;
    client
        .call("subscribe", json!({ "topics": topics }))
        .map_err(|e| e.to_string())?;
    loop {
        let event = client.next_event().map_err(|e| e.to_string())?;
        println!("{event}");
    }
}
