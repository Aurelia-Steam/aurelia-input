//! Daemon connection: calls and events.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use aurelia_input::client::Client;
use serde_json::{Value, json};

/// Retry period while disconnected.
const RETRY: Duration = Duration::from_secs(2);

/// Separate call and event sockets.
pub struct Conn {
    client: Option<Client>,
    last_try: Option<Instant>,
    pub error: Option<String>,
    events: Receiver<Value>,
}

impl Conn {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, events) = mpsc::channel();
        thread::Builder::new()
            .name("daemon-events".into())
            .spawn(move || {
                loop {
                    if let Ok(mut c) = Client::connect() {
                        let topics = json!({ "topics": aurelia_input::rpc::TOPICS });
                        if c.call("subscribe", topics).is_ok() {
                            let _ = tx.send(json!({ "topic": "connected" }));
                            ctx.request_repaint();
                            while let Ok(event) = c.next_event() {
                                if tx.send(event).is_err() {
                                    return;
                                }
                                ctx.request_repaint();
                            }
                            let _ = tx.send(json!({ "topic": "disconnected" }));
                            ctx.request_repaint();
                        }
                    }
                    thread::sleep(RETRY);
                }
            })
            .expect("spawn event thread");
        Self {
            client: None,
            last_try: None,
            error: None,
            events,
        }
    }

    pub fn connected(&mut self) -> bool {
        self.ensure();
        self.client.is_some()
    }

    fn ensure(&mut self) {
        if self.client.is_some() || self.last_try.is_some_and(|t| t.elapsed() < RETRY) {
            return;
        }
        self.last_try = Some(Instant::now());
        match Client::connect() {
            Ok(c) => {
                self.client = Some(c);
                self.error = None;
            }
            Err(e) => self.error = Some(format!("daemon not running ({e})")),
        }
    }

    /// Call; reconnects after I/O errors.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.ensure();
        let client = self.client.as_mut().ok_or_else(|| {
            self.error
                .clone()
                .unwrap_or_else(|| "daemon not running".into())
        })?;
        match client.call(method, params) {
            Ok(v) => Ok(v),
            Err(e)
                if e.code == aurelia_input::rpc::code::FAILED && e.message.contains("closed") =>
            {
                self.client = None;
                self.last_try = None;
                Err(e.message)
            }
            // Daemon predates this GUI.
            Err(e) if e.code == aurelia_input::rpc::code::METHOD_NOT_FOUND => Err(format!(
                "The daemon is older than this GUI ({method} missing). Rebuild it with \
                 `cargo build --features daemon,tray` and restart it."
            )),
            Err(e) => Err(match &e.data {
                Some(d) => format!("{}: {d}", e.message),
                None => e.message,
            }),
        }
    }

    /// Typed call result.
    pub fn get<T: serde::de::DeserializeOwned>(
        &mut self,
        method: &str,
        params: Value,
    ) -> Result<T, String> {
        let v = self.call(method, params)?;
        serde_json::from_value(v).map_err(|e| format!("{method}: {e}"))
    }

    /// Events since last frame.
    pub fn events(&self) -> Vec<Value> {
        self.events.try_iter().collect()
    }
}

/// Daemon binary: beside us, else PATH.
pub fn daemon_binary() -> PathBuf {
    let name = format!("aurelia-input{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join(&name)))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("aurelia-input"))
}

/// Start the daemon detached.
pub fn start_daemon() -> Result<(), String> {
    let mut command = daemon_command();
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Survive Ctrl-C on cargo run.
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window; own process group.
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("start daemon: {e}"))
}

/// Dev builds run their own daemon.
#[cfg(all(any(target_os = "linux", windows), debug_assertions))]
fn daemon_command() -> std::process::Command {
    let exe = std::env::current_exe().unwrap_or_else(|_| daemon_binary());
    let mut command = std::process::Command::new(exe);
    command.arg(DAEMON_FLAG);
    command
}

#[cfg(not(all(any(target_os = "linux", windows), debug_assertions)))]
fn daemon_command() -> std::process::Command {
    let mut command = std::process::Command::new(daemon_binary());
    command.arg("run");
    command
}

/// Runs this binary as the daemon.
pub const DAEMON_FLAG: &str = "--daemon";

/// Swap in a daemon from this build.
#[cfg(all(any(target_os = "linux", windows), debug_assertions))]
pub fn refresh_daemon() -> Result<(), String> {
    if let Ok(mut client) = Client::connect() {
        let status = client
            .call("status", json!({}))
            .map_err(|e| format!("daemon status: {e}"))?;
        if status["build"].as_str() == Some(aurelia_input::BUILD) {
            return Ok(());
        }
        eprintln!("aurelia-input-gui: restarting the daemon with this build");
        client
            .call("daemon.quit", json!({}))
            .map_err(|e| format!("stop old daemon: {e}"))?;
        drop(client);
        let deadline = Instant::now() + Duration::from_secs(5);
        while Client::connect().is_ok() {
            if Instant::now() > deadline {
                return Err("the old daemon did not quit".into());
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
    start_daemon()
}

/// Release builds leave the daemon alone.
#[cfg(not(all(any(target_os = "linux", windows), debug_assertions)))]
pub fn refresh_daemon() -> Result<(), String> {
    Ok(())
}

/// Daemon mode, then exit.
#[cfg(any(target_os = "linux", windows))]
pub fn run_daemon() -> ! {
    let options = aurelia_input::daemon::Options {
        tray: true,
        ..Default::default()
    };
    match aurelia_input::daemon::run(options) {
        Ok(()) => std::process::exit(0),
        Err(e) => {
            eprintln!("aurelia-input: {e}");
            std::process::exit(1)
        }
    }
}
