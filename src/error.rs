use std::fmt;

use crate::kv::ParseError;

/// Any failure reading a config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Broken KeyValues text.
    Kv(ParseError),
    /// Malformed binding string.
    Binding { text: String, reason: &'static str },
    /// Required key absent.
    Missing(&'static str),
    /// Value is not a number.
    Number { key: &'static str, value: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Kv(e) => write!(f, "{e}"),
            Self::Binding { text, reason } => write!(f, "binding \"{text}\": {reason}"),
            Self::Missing(key) => write!(f, "missing key \"{key}\""),
            Self::Number { key, value } => write!(f, "\"{key}\" is not a number: \"{value}\""),
        }
    }
}

impl std::error::Error for Error {}

impl From<ParseError> for Error {
    fn from(e: ParseError) -> Self {
        Self::Kv(e)
    }
}

/// Parse a decimal field.
pub(crate) fn number<T: std::str::FromStr>(key: &'static str, value: &str) -> Result<T, Error> {
    value.trim().parse().map_err(|_| Error::Number {
        key,
        value: value.to_string(),
    })
}
