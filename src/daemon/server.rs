//! Local socket, two threads per client.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::net::{UnixListener, UnixStream, socket_exists};
use crate::rpc::{self, Request};

pub(super) type ConnId = u64;

/// What client threads tell the loop.
pub(super) enum Incoming {
    Opened { conn: ConnId, out: Sender<String> },
    Call { conn: ConnId, request: Request },
    Closed { conn: ConnId },
}

/// Removes the socket file on drop.
pub(super) struct SocketFile(PathBuf);

impl Drop for SocketFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Bind; refuse if a daemon answers.
pub(super) fn listen(path: &Path) -> Result<(SocketFile, Receiver<Incoming>), String> {
    if socket_exists(path) {
        if UnixStream::connect(path).is_ok() {
            return Err(format!("already running on {}", path.display()));
        }
        fs::remove_file(path).map_err(|e| format!("stale socket {}: {e}", path.display()))?;
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let listener = UnixListener::bind(path).map_err(|e| format!("bind {}: {e}", path.display()))?;
    // Only this user may connect.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    }
    let (tx, rx) = mpsc::channel();
    thread::Builder::new()
        .name("rpc-accept".into())
        .spawn(move || {
            let mut next: ConnId = 0;
            for stream in listener.incoming().flatten() {
                next += 1;
                serve(next, stream, tx.clone());
            }
        })
        .map_err(|e| e.to_string())?;
    Ok((SocketFile(path.to_path_buf()), rx))
}

fn serve(conn: ConnId, stream: UnixStream, tx: Sender<Incoming>) {
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let (out, lines) = mpsc::channel::<String>();
    if tx
        .send(Incoming::Opened {
            conn,
            out: out.clone(),
        })
        .is_err()
    {
        return;
    }
    let _ = thread::Builder::new()
        .name(format!("rpc-write-{conn}"))
        .spawn(move || {
            for line in lines {
                if writeln!(writer, "{line}").is_err() {
                    break;
                }
            }
        });
    let _ = thread::Builder::new()
        .name(format!("rpc-read-{conn}"))
        .spawn(move || {
            for line in BufReader::new(stream).lines() {
                let Ok(line) = line else { break };
                if line.trim().is_empty() {
                    continue;
                }
                let sent = match rpc::parse(&line) {
                    Ok(request) => tx.send(Incoming::Call { conn, request }).is_ok(),
                    Err(reply) => out.send(reply).is_ok(),
                };
                if !sent {
                    break;
                }
            }
            let _ = tx.send(Incoming::Closed { conn });
        });
}
