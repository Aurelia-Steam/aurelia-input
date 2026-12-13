//! VIIPER: virtual pads over USB/IP.
//!
//! API: TCP, requests end in NUL,
//! replies are JSON until close.
//! Device stream: 20-byte input frames
//! out, 2-byte rumble (left, right) back.
//! Docs: https://alia5.github.io/VIIPER/

use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::Rumble;
use super::windows::{rumble_from_xinput, xinput_report};
use crate::pad::PadState;

/// API address; localhost only.
const API: ([u8; 4], u16) = ([127, 0, 0, 1], 3242);
/// USB/IP address we start it on.
const USB_ADDR: &str = "127.0.0.1:3241";
/// Overrides the VIIPER executable.
pub const PATH_ENV: &str = "AURELIA_VIIPER";
/// Server start budget.
const START: Duration = Duration::from_secs(5);

fn api() -> SocketAddr {
    SocketAddr::from(API)
}

/// One API call; JSON reply.
fn request(path: &str, payload: Option<&str>) -> io::Result<Value> {
    let mut s = TcpStream::connect_timeout(&api(), Duration::from_secs(1))?;
    // Attaching takes about 2 s.
    s.set_read_timeout(Some(Duration::from_secs(15)))?;
    let mut line = path.to_string();
    if let Some(p) = payload {
        line.push(' ');
        line.push_str(p);
    }
    line.push('\0');
    s.write_all(line.as_bytes())?;
    let mut reply = String::new();
    s.read_to_string(&mut reply)?;
    let value: Value = serde_json::from_str(reply.trim_end()).map_err(io::Error::other)?;
    // Errors are RFC 7807 problems.
    if reply.starts_with("{\"status\":") {
        let detail = value["detail"]
            .as_str()
            .or(value["title"].as_str())
            .unwrap_or("error");
        return Err(io::Error::other(format!("VIIPER {path}: {detail}")));
    }
    Ok(value)
}

/// PadState as VIIPER's xbox360 frame.
pub fn viiper_report(pad: &PadState) -> [u8; 20] {
    let r = xinput_report(pad);
    let mut out = [0u8; 20];
    out[0..4].copy_from_slice(&u32::from(r.buttons.raw).to_le_bytes());
    out[4] = r.left_trigger;
    out[5] = r.right_trigger;
    out[6..8].copy_from_slice(&r.thumb_lx.to_le_bytes());
    out[8..10].copy_from_slice(&r.thumb_ly.to_le_bytes());
    out[10..12].copy_from_slice(&r.thumb_rx.to_le_bytes());
    out[12..14].copy_from_slice(&r.thumb_ry.to_le_bytes());
    // 14..20 reserved.
    out
}

/// Executables to try, in order.
fn candidates() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::env::var_os(PATH_ENV)
        .map(PathBuf::from)
        .into_iter()
        .collect();
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(PathBuf::from))
    {
        out.push(dir.join("viiper.exe"));
        out.push(dir.join("viiper-windows-amd64.exe"));
    }
    // PATH lookup by name.
    out.push(PathBuf::from("viiper"));
    out
}

/// Kills our VIIPER when we exit.
fn kill_with_us(child: &std::process::Child) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    /// Never closed: closes at exit.
    static JOB: OnceLock<usize> = OnceLock::new();
    let job = *JOB.get_or_init(|| {
        // SAFETY: plain Win32 calls; struct zeroed.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return 0;
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            job as usize
        }
    });
    if job != 0 {
        // SAFETY: both handles valid.
        unsafe { AssignProcessToJobObject(job as _, child.as_raw_handle() as _) };
    }
}

/// Running server: reuse, else start one.
fn ensure_server() -> io::Result<()> {
    static STARTING: Mutex<()> = Mutex::new(());
    let _one = STARTING.lock().unwrap_or_else(|e| e.into_inner());
    if request("ping", None).is_ok() {
        return Ok(());
    }
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut last = None;
    for exe in candidates() {
        let spawned = std::process::Command::new(&exe)
            .args([
                "server",
                &format!("--usb.addr={USB_ADDR}"),
                &format!("--api.addr={}", api()),
                "--no-tray",
                "--update-notify=none",
            ])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
        let child = match spawned {
            Ok(child) => child,
            Err(e) => {
                last = Some(e);
                continue;
            }
        };
        kill_with_us(&child);
        eprintln!("aurelia-input: started VIIPER {}", exe.display());
        let deadline = Instant::now() + START;
        while Instant::now() < deadline {
            if request("ping", None).is_ok() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        return Err(io::Error::other(
            "VIIPER started but its API never answered",
        ));
    }
    let why = last.map_or(String::new(), |e| format!(": {e}"));
    Err(io::Error::other(format!(
        "VIIPER not found; put viiper.exe beside aurelia-input or set {PATH_ENV}{why}"
    )))
}

/// A plugged-in device.
struct Attached {
    stream: TcpStream,
    bus: u64,
    dev: String,
}

impl Attached {
    /// Plug in and open the stream.
    fn plug(rumble: Sender<Rumble>) -> io::Result<Self> {
        ensure_server()?;
        let bus = request("bus/create", None)?["busId"]
            .as_u64()
            .ok_or_else(|| io::Error::other("VIIPER bus/create: no busId"))?;
        let add = json!({ "type": "xbox360" }).to_string();
        let dev = match request(&format!("bus/{bus}/add"), Some(&add)) {
            Ok(v) => v["devId"].as_str().unwrap_or("1").to_string(),
            Err(e) => {
                let _ = request("bus/remove", Some(&bus.to_string()));
                return Err(e);
            }
        };
        let mut stream = TcpStream::connect_timeout(&api(), Duration::from_secs(1))?;
        stream.set_nodelay(true)?;
        stream.write_all(format!("bus/{bus}/{dev}\0").as_bytes())?;
        let mut reader = stream.try_clone()?;
        std::thread::Builder::new()
            .name("viiper-rumble".into())
            .spawn(move || {
                let mut buf = [0u8; 2];
                // Ends when the stream closes.
                while reader.read_exact(&mut buf).is_ok() {
                    if rumble.send(rumble_from_xinput(buf[0], buf[1])).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self { stream, bus, dev })
    }

    /// Unplug; the bus goes too.
    fn unplug(self) {
        let _ = self.stream.shutdown(Shutdown::Both);
        let _ = request(&format!("bus/{}/remove", self.bus), Some(&self.dev));
        let _ = request("bus/remove", Some(&self.bus.to_string()));
    }
}

enum State {
    Attaching,
    Ready(Attached),
    Failed,
    /// Pad dropped while attaching.
    Dropped,
}

/// Pad on VIIPER; attaches in the background.
pub struct ViiperPad {
    state: Arc<Mutex<State>>,
    rumble: Receiver<Rumble>,
    last: Option<[u8; 20]>,
}

impl ViiperPad {
    /// Starts attaching; frames wait for it.
    pub fn create() -> Self {
        let state = Arc::new(Mutex::new(State::Attaching));
        let (tx, rumble) = mpsc::channel();
        let shared = state.clone();
        let _ = std::thread::Builder::new()
            .name("viiper-attach".into())
            .spawn(move || {
                let result = Attached::plug(tx);
                let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
                match (result, &*state) {
                    (Ok(a), State::Dropped) => a.unplug(),
                    (Ok(a), _) => {
                        eprintln!("aurelia-input: VIIPER pad on bus {}", a.bus);
                        *state = State::Ready(a);
                    }
                    (Err(e), _) => {
                        eprintln!("aurelia-input: virtual pad unavailable: {e}");
                        *state = State::Failed;
                    }
                }
            });
        Self {
            state,
            rumble,
            last: None,
        }
    }

    /// Send one frame if it changed.
    pub fn send(&mut self, pad: &PadState) -> io::Result<()> {
        let report = viiper_report(pad);
        if self.last == Some(report) {
            return Ok(());
        }
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let State::Ready(attached) = &mut *state else {
            // Not plugged yet: resend later.
            return Ok(());
        };
        if let Err(e) = attached.stream.write_all(&report) {
            // Report once; stop trying.
            if let State::Ready(a) = std::mem::replace(&mut *state, State::Failed) {
                a.unplug();
            }
            return Err(io::Error::other(format!("VIIPER stream: {e}")));
        }
        self.last = Some(report);
        Ok(())
    }

    /// Game rumble; latest request wins.
    pub fn poll_rumble(&mut self) -> Option<Rumble> {
        self.rumble.try_iter().last()
    }
}

impl Drop for ViiperPad {
    fn drop(&mut self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        match std::mem::replace(&mut *state, State::Dropped) {
            State::Ready(a) => a.unplug(),
            // Attach thread cleans up.
            State::Attaching => {}
            State::Failed | State::Dropped => {}
        }
    }
}
