//! Binding strings like "xinput_button A".

use crate::error::Error;

/// One parsed binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub command: Command,
    /// Display label after the comma.
    pub label: Option<String>,
}

/// What a binding does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Steam Input API action.
    GameAction {
        set: String,
        action: String,
    },
    /// Virtual Xbox button, lowercased.
    Xinput(String),
    KeyPress(String),
    MouseButton(String),
    MouseWheel(String),
    /// Steam client command.
    ControllerAction(Vec<String>),
    /// Kind this crate doesn't model.
    Other {
        kind: String,
        args: Vec<String>,
    },
}

impl Command {
    /// Answered through ISteamInput.
    pub fn is_game_action(&self) -> bool {
        matches!(self, Self::GameAction { .. })
    }

    /// Needs virtual pad, keyboard, mouse.
    pub fn is_emulation(&self) -> bool {
        matches!(
            self,
            Self::Xinput(_) | Self::KeyPress(_) | Self::MouseButton(_) | Self::MouseWheel(_)
        )
    }
}

impl Binding {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let fail = |reason| Error::Binding {
            text: text.to_string(),
            reason,
        };
        let (head, tail) = text.split_once(',').unwrap_or((text, ""));
        let label = tail
            .split(',')
            .next()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string);
        let mut words = head.split_whitespace();
        let kind = words.next().ok_or_else(|| fail("empty binding"))?;
        let args: Vec<String> = words.map(str::to_string).collect();
        let one = |args: &[String]| match args {
            [arg] => Ok(arg.clone()),
            _ => Err(fail("expected one argument")),
        };
        let command = match kind {
            "game_action" => match args.as_slice() {
                [set, action] => Command::GameAction {
                    set: set.clone(),
                    action: action.clone(),
                },
                _ => return Err(fail("expected set and action")),
            },
            "xinput_button" => Command::Xinput(one(&args)?.to_ascii_lowercase()),
            "key_press" => Command::KeyPress(one(&args)?),
            "mouse_button" => Command::MouseButton(one(&args)?),
            "mouse_wheel" => Command::MouseWheel(one(&args)?),
            "controller_action" => Command::ControllerAction(args),
            _ => Command::Other {
                kind: kind.to_string(),
                args,
            },
        };
        Ok(Self { command, label })
    }
}

#[cfg(test)]
mod tests;
