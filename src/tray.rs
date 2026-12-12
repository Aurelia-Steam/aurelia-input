//! Tray icon and mode popups.
//!
//! The icon speaks StatusNotifierItem over D-Bus.
//! Popups are desktop notifications; Plasma
//! shows them bottom right.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{MenuItem, RadioGroup, RadioItem, StandardItem};
use notify_rust::{Hint, Notification, Timeout};

use crate::mode::Mode;

/// Name in tray and popups.
pub const APP_NAME: &str = "Aurelia Input";
/// Popup display time.
pub const POPUP_MS: u32 = 2000;
/// How to switch by hand.
pub const SWITCH_HINT: &str = "Hold ≡ for one second to switch.";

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

/// Popup title and body.
pub fn popup_text(mode: Mode) -> (String, String) {
    (
        format!("{} mode", mode.label()),
        format!("{}\n{SWITCH_HINT}", mode.description()),
    )
}

struct Icon {
    mode: Mode,
    controllers: Vec<String>,
    requests: Sender<Request>,
}

impl ksni::Tray for Icon {
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        "aurelia-input".into()
    }

    fn category(&self) -> ksni::Category {
        ksni::Category::Hardware
    }

    fn title(&self) -> String {
        format!("{APP_NAME}: {} mode", self.mode.label())
    }

    fn icon_name(&self) -> String {
        self.mode.icon_name().into()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            icon_name: self.icon_name(),
            title: self.title(),
            description: controller_status(&self.controllers),
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let selected = Mode::ALL.iter().position(|&m| m == self.mode);
        vec![
            StandardItem {
                label: controller_status(&self.controllers),
                enabled: false,
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            RadioGroup {
                selected: selected.unwrap_or(0),
                select: Box::new(|this: &mut Self, at| {
                    let _ = this.requests.send(Request::SetMode(Mode::ALL[at]));
                }),
                options: Mode::ALL
                    .iter()
                    .map(|m| RadioItem {
                        label: format!("{} mode", m.label()),
                        icon_name: m.icon_name().into(),
                        ..Default::default()
                    })
                    .collect(),
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.requests.send(Request::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// Live tray icon; removed on drop.
pub struct Tray {
    handle: Handle<Icon>,
    requests: Receiver<Request>,
    popups: Sender<Mode>,
    controllers: Vec<String>,
}

impl Tray {
    /// Show the icon; no popup yet.
    pub fn spawn(mode: Mode) -> Result<Self, String> {
        let (sender, requests) = mpsc::channel();
        let icon = Icon {
            mode,
            controllers: Vec::new(),
            requests: sender,
        };
        let handle = icon.spawn().map_err(|e| format!("tray: {e}"))?;
        let (popups, queue) = mpsc::channel();
        thread::Builder::new()
            .name("mode-popup".into())
            .spawn(move || popup_loop(queue))
            .map_err(|e| format!("popup thread: {e}"))?;
        Ok(Self {
            handle,
            requests,
            popups,
            controllers: Vec::new(),
        })
    }

    /// Update icon and show popup.
    pub fn set_mode(&self, mode: Mode) {
        self.handle.update(|icon| icon.mode = mode);
        let _ = self.popups.send(mode);
    }

    /// Update names when they change.
    pub fn set_controllers(&mut self, names: Vec<String>) {
        if names != self.controllers {
            self.controllers = names.clone();
            self.handle.update(|icon| icon.controllers = names);
        }
    }

    /// Menu clicks since last call.
    pub fn requests(&self) -> Vec<Request> {
        self.requests.try_iter().collect()
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.handle.shutdown().wait();
    }
}

/// Shows popups, replacing the last.
fn popup_loop(modes: Receiver<Mode>) {
    let mut last = None;
    for mode in modes {
        let (summary, body) = popup_text(mode);
        let mut popup = Notification::new();
        popup
            .appname(APP_NAME)
            .summary(&summary)
            .body(&body)
            .icon(mode.icon_name())
            .timeout(Timeout::Milliseconds(POPUP_MS))
            .hint(Hint::Transient(true));
        if let Some(id) = last {
            popup.id(id);
        }
        match popup.show() {
            Ok(shown) => last = Some(shown.id()),
            Err(e) => eprintln!("mode popup: {e}"),
        }
    }
}

#[cfg(test)]
mod tests;
