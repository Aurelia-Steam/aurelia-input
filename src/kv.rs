//! Steam text KeyValues, order kept.

use std::fmt;
use std::iter::Peekable;
use std::str::Chars;

/// One KeyValues value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Obj(Obj),
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s),
            Self::Obj(_) => None,
        }
    }

    pub fn as_obj(&self) -> Option<&Obj> {
        match self {
            Self::Obj(o) => Some(o),
            Self::Str(_) => None,
        }
    }
}

/// Ordered entries; duplicate keys allowed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Obj {
    pub entries: Vec<(String, Value)>,
}

impl Obj {
    /// Entries matching key, any case.
    pub fn get_all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Value> + 'a {
        self.entries
            .iter()
            .filter(move |(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.matching(key).next()
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        self.matching(key).find_map(Value::as_str)
    }

    pub fn obj(&self, key: &str) -> Option<&Obj> {
        self.matching(key).find_map(Value::as_obj)
    }

    /// Like get_all, key borrowed briefly.
    fn matching<'s, 'k>(&'s self, key: &'k str) -> impl Iterator<Item = &'s Value> + use<'s, 'k> {
        self.entries
            .iter()
            .filter(move |(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }

    pub fn objs<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Obj> + 'a {
        self.get_all(key).filter_map(Value::as_obj)
    }

    pub fn strs<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.get_all(key).filter_map(Value::as_str)
    }

    /// String entries only, in order.
    pub fn str_pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries
            .iter()
            .filter_map(|(k, v)| v.as_str().map(|s| (k.as_str(), s)))
    }

    /// Object entries only, in order.
    pub fn obj_pairs(&self) -> impl Iterator<Item = (&str, &Obj)> {
        self.entries
            .iter()
            .filter_map(|(k, v)| v.as_obj().map(|o| (k.as_str(), o)))
    }

    pub fn push_str(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.entries.push((key.into(), Value::Str(value.into())));
    }

    pub fn push_obj(&mut self, key: impl Into<String>, value: Obj) {
        self.entries.push((key.into(), Value::Obj(value)));
    }
}

/// Where and why parsing failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: &'static str,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

/// Parse a whole document.
pub fn parse(text: &str) -> Result<Obj, ParseError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lexer = Lexer {
        chars: text.chars().peekable(),
        line: 1,
    };
    body(&mut lexer, false)
}

/// Parse; return the single root.
pub fn parse_root(text: &str) -> Result<(String, Obj), ParseError> {
    let mut doc = parse(text)?;
    match doc.entries.len() {
        1 => match doc.entries.pop() {
            Some((key, Value::Obj(obj))) => Ok((key, obj)),
            _ => Err(ParseError {
                line: 1,
                message: "root is not an object",
            }),
        },
        _ => Err(ParseError {
            line: 1,
            message: "expected exactly one root key",
        }),
    }
}

/// Serialize in Steam's tab style.
pub fn write(root_key: &str, root: &Obj) -> String {
    let mut out = String::new();
    write_entry(&mut out, 0, root_key, &Value::Obj(root.clone()));
    out
}

fn write_entry(out: &mut String, depth: usize, key: &str, value: &Value) {
    let indent = "\t".repeat(depth);
    match value {
        Value::Str(s) => {
            out.push_str(&format!(
                "{indent}\"{}\"\t\t\"{}\"\n",
                escape(key),
                escape(s)
            ));
        }
        Value::Obj(obj) => {
            out.push_str(&format!("{indent}\"{}\"\n{indent}{{\n", escape(key)));
            for (k, v) in &obj.entries {
                write_entry(out, depth + 1, k, v);
            }
            out.push_str(&format!("{indent}}}\n"));
        }
    }
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

enum Tok {
    Str(String),
    Open,
    Close,
    End,
}

struct Lexer<'a> {
    chars: Peekable<Chars<'a>>,
    line: usize,
}

impl Lexer<'_> {
    fn error(&self, message: &'static str) -> ParseError {
        ParseError {
            line: self.line,
            message,
        }
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.chars.next();
        if c == Some('\n') {
            self.line += 1;
        }
        c
    }

    fn next(&mut self) -> Result<Tok, ParseError> {
        loop {
            match self.chars.peek().copied() {
                None => return Ok(Tok::End),
                Some(c) if c.is_whitespace() => {
                    self.bump();
                }
                Some('/') => {
                    self.bump();
                    if self.chars.peek() != Some(&'/') {
                        return Ok(Tok::Str(self.bare("/")));
                    }
                    while let Some(c) = self.bump() {
                        if c == '\n' {
                            break;
                        }
                    }
                }
                Some('{') => {
                    self.bump();
                    return Ok(Tok::Open);
                }
                Some('}') => {
                    self.bump();
                    return Ok(Tok::Close);
                }
                Some('"') => {
                    self.bump();
                    return self.quoted().map(Tok::Str);
                }
                Some(_) => return Ok(Tok::Str(self.bare(""))),
            }
        }
    }

    fn quoted(&mut self) -> Result<String, ParseError> {
        let mut s = String::new();
        loop {
            match self.bump() {
                None => return Err(self.error("unterminated string")),
                Some('"') => return Ok(s),
                Some('\\') => match self.chars.peek().copied() {
                    Some('"') => {
                        self.bump();
                        s.push('"');
                    }
                    Some('\\') => {
                        self.bump();
                        s.push('\\');
                    }
                    Some('n') => {
                        self.bump();
                        s.push('\n');
                    }
                    Some('t') => {
                        self.bump();
                        s.push('\t');
                    }
                    // Keep unknown escapes, e.g. paths.
                    _ => s.push('\\'),
                },
                Some(c) => s.push(c),
            }
        }
    }

    fn bare(&mut self, prefix: &str) -> String {
        let mut s = prefix.to_string();
        while let Some(&c) = self.chars.peek() {
            if c.is_whitespace() || matches!(c, '{' | '}' | '"') {
                break;
            }
            s.push(c);
            self.bump();
        }
        s
    }
}

/// Platform conditional like [$WIN32].
fn is_conditional(s: &str) -> bool {
    s.starts_with('[') && s.ends_with(']')
}

fn body(lexer: &mut Lexer<'_>, nested: bool) -> Result<Obj, ParseError> {
    let mut obj = Obj::default();
    loop {
        match lexer.next()? {
            Tok::End if nested => return Err(lexer.error("unclosed '{'")),
            Tok::End => return Ok(obj),
            Tok::Close if nested => return Ok(obj),
            Tok::Close => return Err(lexer.error("unexpected '}'")),
            Tok::Open => return Err(lexer.error("'{' without a key")),
            Tok::Str(key) if is_conditional(&key) => {}
            Tok::Str(key) => match lexer.next()? {
                Tok::Str(value) => obj.push_str(key, value),
                Tok::Open => {
                    let child = body(lexer, true)?;
                    obj.push_obj(key, child);
                }
                Tok::Close | Tok::End => return Err(lexer.error("key without a value")),
            },
        }
    }
}

#[cfg(test)]
mod tests;
