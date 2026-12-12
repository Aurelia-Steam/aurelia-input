//! Tray icon and mode popups.
//!
//! Icon: Aurelia logo via StatusNotifierItem.
//! Popups: notifications, Plasma bottom right.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{MenuItem, RadioGroup, RadioItem, StandardItem};
use notify_rust::{Hint, Notification, Timeout};

use crate::mode::Mode;
use crate::settings::Popup;

/// Name in tray and popups.
pub const APP_NAME: &str = "Aurelia Input";

/// Logo pixmaps; see tools/tray_icons.sh.
const LOGOS: [(usize, &[u8]); 4] = [
    (22, include_bytes!("../assets/tray/logo_22.rgba")),
    (32, include_bytes!("../assets/tray/logo_32.rgba")),
    (48, include_bytes!("../assets/tray/logo_48.rgba")),
    (64, include_bytes!("../assets/tray/logo_64.rgba")),
];

/// RGBA rows to SNI ARGB.
pub fn rgba_to_argb(rgba: &[u8], size: usize, upside_down: bool) -> Vec<u8> {
    let row = size * 4;
    let mut out = Vec::with_capacity(rgba.len());
    let mut emit = |line: &[u8]| {
        for &[r, g, b, a] in line.as_chunks::<4>().0 {
            out.extend_from_slice(&[a, r, g, b]);
        }
    };
    if upside_down {
        rgba.chunks_exact(row).rev().for_each(&mut emit);
    } else {
        rgba.chunks_exact(row).for_each(&mut emit);
    }
    out
}

/// Aurelia logo; desktop mode flips it.
pub fn logo(mode: Mode) -> Vec<ksni::Icon> {
    LOGOS
        .iter()
        .map(|&(size, rgba)| ksni::Icon {
            width: size as i32,
            height: size as i32,
            data: rgba_to_argb(rgba, size, mode == Mode::Desktop),
        })
        .collect()
}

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

struct Icon {
    mode: Mode,
    controllers: Vec<String>,
    detail: Option<String>,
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

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        logo(self.mode)
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            icon_pixmap: self.icon_pixmap(),
            title: self.title(),
            description: controller_status(&self.controllers),
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let selected = Mode::ALL.iter().position(|&m| m == self.mode);
        let info = |label: String| -> MenuItem<Self> {
            StandardItem {
                label,
                enabled: false,
                ..Default::default()
            }
            .into()
        };
        let mut items = vec![info(controller_status(&self.controllers))];
        items.extend(self.detail.clone().map(info));
        items.extend([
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
        ]);
        items
    }
}

/// Live tray icon; removed on drop.
pub struct Tray {
    handle: Handle<Icon>,
    requests: Receiver<Request>,
    popups: Sender<(Mode, u32)>,
    popup: Popup,
    controllers: Vec<String>,
}

impl Tray {
    /// Show the icon; no popup yet.
    pub fn spawn(mode: Mode) -> Result<Self, String> {
        let (sender, requests) = mpsc::channel();
        let icon = Icon {
            mode,
            controllers: Vec::new(),
            detail: None,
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
            popup: Popup::default(),
            controllers: Vec::new(),
        })
    }

    /// Update icon and show popup.
    pub fn set_mode(&self, mode: Mode) {
        self.handle.update(|icon| icon.mode = mode);
        if self.popup.enabled {
            let _ = self.popups.send((mode, self.popup.ms));
        }
    }

    /// Popup settings from settings.
    pub fn set_popup(&mut self, popup: Popup) {
        self.popup = popup;
    }

    /// Extra menu line, e.g. layout.
    pub fn set_detail(&self, detail: Option<String>) {
        self.handle.update(|icon| icon.detail = detail);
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

/// Shows popups, closing the last.
fn popup_loop(modes: Receiver<(Mode, u32)>) {
    let mut last: Option<notify_rust::NotificationHandle> = None;
    for (mode, ms) in modes {
        // Replacing an expired popup shows nothing.
        if let Some(old) = last.take() {
            old.close();
        }
        let summary = popup_text(mode);
        let mut popup = Notification::new();
        popup
            .appname(APP_NAME)
            .summary(&summary)
            .icon(mode.icon_name())
            .timeout(Timeout::Milliseconds(ms))
            .hint(Hint::Transient(true));
        match popup.show() {
            Ok(shown) => last = Some(shown),
            Err(e) => eprintln!("mode popup: {e}"),
        }
    }
}

#[cfg(test)]
mod tests;
