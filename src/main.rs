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
  aurelia-input launch [--steam APPID | --game ID] [--layout ID] -- CMD...
                                    run a game with its layout;
                                    Steam: launch -- %command%
  aurelia-input --version | --help

API: JSON-RPC 2.0 over $XDG_RUNTIME_DIR/aurelia-input.sock
     (Windows: %LOCALAPPDATA%\\aurelia-input\\aurelia-input.sock)
Docs: aurelia-input/docs/api.md";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match words.as_slice() {
        [] | ["run", ..] | ["--no-tray"] => run(&words),
        ["call", method, rest @ ..] => call(method, rest),
        ["watch", topics @ ..] => watch(topics),
        ["launch", rest @ ..] => launch(rest),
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

/// Game id: flags, else Steam env.
fn launch_game(flags: &[&str]) -> Result<(Option<String>, Option<String>), String> {
    let mut game = None;
    let mut layout = None;
    let mut it = flags.iter();
    while let Some(flag) = it.next() {
        let mut value = || {
            it.next()
                .map(|v| v.to_string())
                .ok_or(format!("{flag} needs a value"))
        };
        match *flag {
            "--steam" => game = Some(format!("steam:{}", value()?)),
            "--game" => game = Some(value()?),
            "--layout" => layout = Some(value()?),
            other => return Err(format!("unknown launch flag {other}")),
        }
    }
    if game.is_none() {
        // Steam launch options set these.
        let env = ["SteamAppId", "STEAM_COMPAT_APP_ID", "SteamGameId"];
        game = env
            .iter()
            .filter_map(|k| std::env::var(k).ok())
            .find(|v| v.parse::<u32>().is_ok_and(|n| n != 0))
            .map(|id| format!("steam:{id}"));
    }
    Ok((game, layout))
}

fn launch(rest: &[&str]) -> Result<(), String> {
    let split = rest
        .iter()
        .position(|a| *a == "--")
        .ok_or("launch needs -- before the command")?;
    let (game, layout) = launch_game(&rest[..split])?;
    let command = &rest[split + 1..];
    let (program, args) = command.split_first().ok_or("launch needs a command")?;
    // Game runs even without daemon.
    let mut client = connect()
        .inspect_err(|e| eprintln!("aurelia-input: no session: {e}"))
        .ok();
    let backend = client
        .as_mut()
        .and_then(|c| c.call("status", json!({})).ok())
        .map(|s| s["input_backend"].clone());
    let mut cmd = std::process::Command::new(program);
    cmd.args(args);
    if backend.is_some_and(|b| b == "steam") {
        let ignore = std::env::var("SDL_GAMECONTROLLER_IGNORE_DEVICES").ok();
        cmd.envs(aurelia_input::output::steam_game_env(ignore.as_deref()));
    }
    let mut child = cmd.spawn().map_err(|e| format!("{program}: {e}"))?;
    let session = json!({ "game": game, "layout": layout, "pid": child.id() });
    if let Some(c) = client.as_mut()
        && let Err(e) = c.call("session.start", session)
    {
        eprintln!("aurelia-input: no session: {e}");
        client = None;
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if let Some(c) = client.as_mut() {
        let _ = c.call("session.stop", json!({}));
    }
    if status.success() {
        Ok(())
    } else {
        std::process::exit(status.code().unwrap_or(1));
    }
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
