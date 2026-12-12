//! Which physical controller this is.

use serde::{Deserialize, Serialize};

/// Controller families with own layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PadKind {
    /// Steam Controller (2026), Triton.
    #[default]
    SteamController,
    Xbox360,
    /// Single Joy-Con, held sideways.
    JoyConLeft,
    JoyConRight,
    /// Both Joy-Cons as one pad.
    JoyConPair,
    /// Anything else SDL knows.
    Other,
}

/// Valve's Steam Controller (2026) ids.
pub const TRITON_PRODUCTS: [u16; 4] = [0x1302, 0x1303, 0x1304, 0x1305];

impl PadKind {
    /// Choices in the GUI, list order.
    pub const ALL: [PadKind; 5] = [
        PadKind::SteamController,
        PadKind::Xbox360,
        PadKind::JoyConLeft,
        PadKind::JoyConRight,
        PadKind::JoyConPair,
    ];

    /// Steam Controller by USB id.
    pub fn is_triton(vendor: u16, product: u16) -> bool {
        vendor == 0x28de && TRITON_PRODUCTS.contains(&product)
    }

    pub fn label(self) -> &'static str {
        match self {
            PadKind::SteamController => "Steam Controller (2026)",
            PadKind::Xbox360 => "Xbox 360",
            PadKind::JoyConLeft => "Joy-Con (L)",
            PadKind::JoyConRight => "Joy-Con (R)",
            PadKind::JoyConPair => "Joy-Con pair",
            PadKind::Other => "Other gamepad",
        }
    }

    /// Steam's controller_type for configs.
    pub fn steam_type(self) -> &'static str {
        match self {
            PadKind::SteamController => "controller_triton",
            PadKind::Xbox360 => "controller_xbox360",
            PadKind::JoyConLeft => "controller_switch_joycon_left",
            PadKind::JoyConRight => "controller_switch_joycon_right",
            // Steam treats pairs as Pro.
            PadKind::JoyConPair => "controller_switch_pro",
            PadKind::Other => "controller_xboxone",
        }
    }

    /// Template families, closest first.
    pub fn template_families(self) -> &'static [&'static str] {
        match self {
            // No Triton templates; Deck matches.
            PadKind::SteamController => &["neptune", "xboxone"],
            PadKind::Xbox360 => &["xbox360", "xboxone"],
            PadKind::JoyConLeft => &["switch_joycon_left", "switch_pro"],
            PadKind::JoyConRight => &["switch_joycon_right", "switch_pro"],
            PadKind::JoyConPair => &["switch_pro", "xboxone"],
            PadKind::Other => &["xboxone", "xbox360"],
        }
    }

    /// Only the Triton takes Valve reports.
    pub fn takes_triton_reports(self) -> bool {
        self == PadKind::SteamController
    }
}

#[cfg(test)]
mod tests;
