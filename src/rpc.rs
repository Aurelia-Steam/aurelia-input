//! JSON-RPC 2.0, one message per line.

use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{Value, json};

/// Bumped on breaking API changes.
pub const PROTOCOL: u32 = 1;
/// Event topics clients can subscribe.
pub const TOPICS: &[&str] = &[
    "mode",
    "controllers",
    "session",
    "layouts",
    "settings",
    "input",
    "state",
];

/// Overrides the socket path.
pub const SOCKET_ENV: &str = "AURELIA_INPUT_SOCKET";

/// JSON-RPC and app error codes.
pub mod code {
    pub const PARSE: i64 = -32700;
    pub const INVALID_REQUEST: i64 = -32600;
    pub const METHOD_NOT_FOUND: i64 = -32601;
    pub const INVALID_PARAMS: i64 = -32602;
    /// Request understood, but failed.
    pub const FAILED: i64 = -32000;
    /// Named thing doesn't exist.
    pub const NOT_FOUND: i64 = -32001;
    /// Layout didn't pass the schema.
    pub const INVALID_LAYOUT: i64 = -32002;
}

/// One incoming call.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Request {
    /// None for notifications.
    #[serde(default)]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

/// Error sent back to callers.
#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

impl RpcError {
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    pub fn params(message: impl Into<String>) -> Self {
        Self::new(code::INVALID_PARAMS, message)
    }

    pub fn failed(message: impl Into<String>) -> Self {
        Self::new(code::FAILED, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(code::NOT_FOUND, message)
    }

    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.message, self.code)?;
        if let Some(data) = &self.data {
            write!(f, ": {data}")?;
        }
        Ok(())
    }
}

impl std::error::Error for RpcError {}

/// Parse a line; errors are replies.
pub fn parse(line: &str) -> Result<Request, String> {
    let value: Value = serde_json::from_str(line)
        .map_err(|e| error(&Value::Null, &RpcError::new(code::PARSE, e.to_string())))?;
    let id = value.get("id").cloned().unwrap_or(Value::Null);
    if value.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        let e = RpcError::new(code::INVALID_REQUEST, "jsonrpc must be \"2.0\"");
        return Err(error(&id, &e));
    }
    serde_json::from_value(value)
        .map_err(|e| error(&id, &RpcError::new(code::INVALID_REQUEST, e.to_string())))
}

/// Success reply line.
pub fn result(id: &Value, result: &Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

/// Error reply line.
pub fn error(id: &Value, e: &RpcError) -> String {
    let mut body = json!({ "code": e.code, "message": e.message });
    if let Some(data) = &e.data {
        body["data"] = data.clone();
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": body }).to_string()
}

/// Event notification line.
pub fn event(topic: &str, mut params: Value) -> String {
    if let Value::Object(map) = &mut params {
        map.insert("topic".into(), topic.into());
    }
    json!({ "jsonrpc": "2.0", "method": "event", "params": params }).to_string()
}

/// $AURELIA_INPUT_SOCKET, else XDG runtime.
///
/// Windows: %LOCALAPPDATA%, per user.
pub fn socket_path() -> PathBuf {
    if let Some(path) = std::env::var_os(SOCKET_ENV) {
        return path.into();
    }
    #[cfg(windows)]
    if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(dir)
            .join("aurelia-input")
            .join("aurelia-input.sock");
    }
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(dir) => PathBuf::from(dir).join("aurelia-input.sock"),
        None => {
            let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
            std::env::temp_dir().join(format!("aurelia-input-{user}.sock"))
        }
    }
}

/// Typed params or invalid-params error.
pub fn params<T: serde::de::DeserializeOwned>(value: &Value) -> Result<T, RpcError> {
    let value = if value.is_null() {
        json!({})
    } else {
        value.clone()
    };
    serde_json::from_value(value).map_err(|e| RpcError::params(e.to_string()))
}

#[cfg(test)]
mod tests;
