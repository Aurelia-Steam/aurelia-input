//! Open Steam Input for Aurelia.

/// Changes whenever this crate rebuilds.
pub const BUILD: &str = env!("AURELIA_INPUT_BUILD");

pub mod appinfo;
pub mod binding;
#[cfg(unix)]
pub mod client;
pub mod config;
pub mod configset;
#[cfg(all(feature = "daemon", target_os = "linux"))]
pub mod daemon;
pub mod device;
pub mod engine;
mod error;
pub mod kind;
pub mod kv;
pub mod layout;
pub mod manifest;
pub mod mode;
pub mod output;
pub mod pad;
pub mod process;
pub mod rpc;
pub mod schema;
pub mod settings;
pub mod steam_layouts;
pub mod store;
pub mod templates;
#[cfg(all(feature = "tray", target_os = "linux"))]
pub mod tray;

pub use binding::{Binding, Command};
pub use config::{ConfigKind, ControllerConfig};
pub use configset::{ConfigSet, Selection};
pub use engine::{Engine, Output};
pub use error::Error;
pub use layout::Layout;
pub use manifest::ActionManifest;
pub use mode::{Mode, ModeSwitch};
pub use pad::{Button, Motion, PadState, Stick, Touch};
