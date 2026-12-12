//! Blocking client for the daemon.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

use serde_json::{Value, json};

use crate::rpc::{RpcError, code, socket_path};

/// One socket connection.
pub struct Client {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    next_id: u64,
    /// Events read while awaiting replies.
    events: VecDeque<Value>,
}

impl Client {
    /// Connect to the default socket.
    pub fn connect() -> io::Result<Self> {
        Self::connect_to(&socket_path())
    }

    pub fn connect_to(path: &Path) -> io::Result<Self> {
        let writer = UnixStream::connect(path)?;
        let reader = BufReader::new(writer.try_clone()?);
        Ok(Self {
            reader,
            writer,
            next_id: 1,
            events: VecDeque::new(),
        })
    }

    fn read_message(&mut self) -> Result<Value, RpcError> {
        let mut line = String::new();
        let read = self
            .reader
            .read_line(&mut line)
            .map_err(|e| RpcError::failed(e.to_string()))?;
        if read == 0 {
            return Err(RpcError::failed("daemon closed the connection"));
        }
        serde_json::from_str(&line).map_err(|e| RpcError::new(code::PARSE, e.to_string()))
    }

    /// Call a method, await reply.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, RpcError> {
        let id = self.next_id;
        self.next_id += 1;
        let line = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        writeln!(self.writer, "{line}").map_err(|e| RpcError::failed(e.to_string()))?;
        loop {
            let message = self.read_message()?;
            if message.get("id") != Some(&json!(id)) {
                if message.get("method").is_some() {
                    self.events.push_back(message["params"].clone());
                }
                continue;
            }
            if let Some(e) = message.get("error") {
                return Err(RpcError {
                    code: e["code"].as_i64().unwrap_or(code::FAILED),
                    message: e["message"].as_str().unwrap_or_default().to_string(),
                    data: e.get("data").cloned(),
                });
            }
            return Ok(message["result"].clone());
        }
    }

    /// Next event; blocks until one.
    pub fn next_event(&mut self) -> Result<Value, RpcError> {
        if let Some(event) = self.events.pop_front() {
            return Ok(event);
        }
        loop {
            let message = self.read_message()?;
            if message.get("method").is_some() {
                return Ok(message["params"].clone());
            }
        }
    }
}
