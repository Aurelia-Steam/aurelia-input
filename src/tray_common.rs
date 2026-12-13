//! Tray text shared by Linux and Windows.

use crate::mode::Mode;

/// Name in tray and popups.
pub const APP_NAME: &str = "Aurelia Input";

/// Menu choice for the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    SetMode(Mode),
    Quit,
}

/// Tray line for connected controllers.
pub fn controller_status(names: &[String]) -> String {
    match names {
        [] => "No controller connected".into(),
        [one] => one.clone(),
        many => format!("{} controllers: {}", many.len(), many.join(", ")),
    }
}

/// Popup title, no body.
pub fn popup_text(mode: Mode) -> String {
    format!("{} mode", mode.label())
}
