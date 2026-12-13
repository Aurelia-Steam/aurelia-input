//! Open Steam Input for Aurelia.

/// Changes whenever this crate rebuilds.
pub const BUILD: &str = env!("AURELIA_INPUT_BUILD");

pub mod appinfo;
pub mod binding;
#[cfg(any(unix, windows))]
pub mod client;
pub mod config;
pub mod configset;
#[cfg(all(feature = "daemon", any(target_os = "linux", windows)))]
pub mod daemon;
pub mod device;
pub mod engine;
mod error;
pub mod kind;
pub mod kv;
pub mod layout;
pub mod manifest;
pub mod mode;
#[cfg(any(unix, windows))]
mod net;
pub mod output;
pub mod pad;
#[cfg(windows)]
mod platform;
pub mod process;
pub mod rpc;
pub mod schema;
pub mod settings;
pub mod steam_layouts;
pub mod store;
pub mod templates;
#[cfg(all(feature = "tray", target_os = "linux"))]
pub mod tray;
#[cfg(all(feature = "tray", windows))]
#[path = "tray_windows.rs"]
pub mod tray;
#[cfg(all(feature = "tray", any(target_os = "linux", windows)))]
mod tray_common;

pub use binding::{Binding, Command};
pub use config::{ConfigKind, ControllerConfig};
pub use configset::{ConfigSet, Selection};
pub use engine::{Engine, Output};
pub use error::Error;
pub use layout::Layout;
pub use manifest::ActionManifest;
pub use mode::{Mode, ModeSwitch};
pub use pad::{Button, Motion, PadState, Stick, Touch};
