//! Steam key names to Linux codes.
//!
//! Generated from linux/input-event-codes.h.

/// Steam key_press name, Linux KEY_*.
pub const KEYS: [(&str, u16); 122] = [
    ("A", 30),                    // KEY_A
    ("B", 48),                    // KEY_B
    ("C", 46),                    // KEY_C
    ("D", 32),                    // KEY_D
    ("E", 18),                    // KEY_E
    ("F", 33),                    // KEY_F
    ("G", 34),                    // KEY_G
    ("H", 35),                    // KEY_H
    ("I", 23),                    // KEY_I
    ("J", 36),                    // KEY_J
    ("K", 37),                    // KEY_K
    ("L", 38),                    // KEY_L
    ("M", 50),                    // KEY_M
    ("N", 49),                    // KEY_N
    ("O", 24),                    // KEY_O
    ("P", 25),                    // KEY_P
    ("Q", 16),                    // KEY_Q
    ("R", 19),                    // KEY_R
    ("S", 31),                    // KEY_S
    ("T", 20),                    // KEY_T
    ("U", 22),                    // KEY_U
    ("V", 47),                    // KEY_V
    ("W", 17),                    // KEY_W
    ("X", 45),                    // KEY_X
    ("Y", 21),                    // KEY_Y
    ("Z", 44),                    // KEY_Z
    ("0", 11),                    // KEY_0
    ("1", 2),                     // KEY_1
    ("2", 3),                     // KEY_2
    ("3", 4),                     // KEY_3
    ("4", 5),                     // KEY_4
    ("5", 6),                     // KEY_5
    ("6", 7),                     // KEY_6
    ("7", 8),                     // KEY_7
    ("8", 9),                     // KEY_8
    ("9", 10),                    // KEY_9
    ("F1", 59),                   // KEY_F1
    ("F2", 60),                   // KEY_F2
    ("F3", 61),                   // KEY_F3
    ("F4", 62),                   // KEY_F4
    ("F5", 63),                   // KEY_F5
    ("F6", 64),                   // KEY_F6
    ("F7", 65),                   // KEY_F7
    ("F8", 66),                   // KEY_F8
    ("F9", 67),                   // KEY_F9
    ("F10", 68),                  // KEY_F10
    ("F11", 87),                  // KEY_F11
    ("F12", 88),                  // KEY_F12
    ("F13", 183),                 // KEY_F13
    ("F14", 184),                 // KEY_F14
    ("F15", 185),                 // KEY_F15
    ("F16", 186),                 // KEY_F16
    ("F17", 187),                 // KEY_F17
    ("F18", 188),                 // KEY_F18
    ("F19", 189),                 // KEY_F19
    ("F20", 190),                 // KEY_F20
    ("F21", 191),                 // KEY_F21
    ("F22", 192),                 // KEY_F22
    ("F23", 193),                 // KEY_F23
    ("F24", 194),                 // KEY_F24
    ("KEYPAD_0", 82),             // KEY_KP0
    ("KEYPAD_1", 79),             // KEY_KP1
    ("KEYPAD_2", 80),             // KEY_KP2
    ("KEYPAD_3", 81),             // KEY_KP3
    ("KEYPAD_4", 75),             // KEY_KP4
    ("KEYPAD_5", 76),             // KEY_KP5
    ("KEYPAD_6", 77),             // KEY_KP6
    ("KEYPAD_7", 71),             // KEY_KP7
    ("KEYPAD_8", 72),             // KEY_KP8
    ("KEYPAD_9", 73),             // KEY_KP9
    ("ESCAPE", 1),                // KEY_ESC
    ("TAB", 15),                  // KEY_TAB
    ("SPACE", 57),                // KEY_SPACE
    ("RETURN", 28),               // KEY_ENTER
    ("ENTER", 28),                // KEY_ENTER
    ("BACKSPACE", 14),            // KEY_BACKSPACE
    ("DELETE", 111),              // KEY_DELETE
    ("INSERT", 110),              // KEY_INSERT
    ("HOME", 102),                // KEY_HOME
    ("END", 107),                 // KEY_END
    ("PAGE_UP", 104),             // KEY_PAGEUP
    ("PAGE_DOWN", 109),           // KEY_PAGEDOWN
    ("UP_ARROW", 103),            // KEY_UP
    ("DOWN_ARROW", 108),          // KEY_DOWN
    ("LEFT_ARROW", 105),          // KEY_LEFT
    ("RIGHT_ARROW", 106),         // KEY_RIGHT
    ("LEFT_SHIFT", 42),           // KEY_LEFTSHIFT
    ("RIGHT_SHIFT", 54),          // KEY_RIGHTSHIFT
    ("LEFT_CONTROL", 29),         // KEY_LEFTCTRL
    ("RIGHT_CONTROL", 97),        // KEY_RIGHTCTRL
    ("LEFT_ALT", 56),             // KEY_LEFTALT
    ("RIGHT_ALT", 100),           // KEY_RIGHTALT
    ("LEFT_WINDOWS", 125),        // KEY_LEFTMETA
    ("RIGHT_WINDOWS", 126),       // KEY_RIGHTMETA
    ("CAPSLOCK", 58),             // KEY_CAPSLOCK
    ("NUM_LOCK", 69),             // KEY_NUMLOCK
    ("SCROLL_LOCK", 70),          // KEY_SCROLLLOCK
    ("PRINT_SCREEN", 99),         // KEY_SYSRQ
    ("BACK_TICK", 41),            // KEY_GRAVE
    ("DASH", 12),                 // KEY_MINUS
    ("EQUALS", 13),               // KEY_EQUAL
    ("LEFT_BRACKET", 26),         // KEY_LEFTBRACE
    ("RIGHT_BRACKET", 27),        // KEY_RIGHTBRACE
    ("BACKSLASH", 43),            // KEY_BACKSLASH
    ("SEMICOLON", 39),            // KEY_SEMICOLON
    ("SINGLE_QUOTE", 40),         // KEY_APOSTROPHE
    ("COMMA", 51),                // KEY_COMMA
    ("PERIOD", 52),               // KEY_DOT
    ("FORWARD_SLASH", 53),        // KEY_SLASH
    ("KEYPAD_ASTERISK", 55),      // KEY_KPASTERISK
    ("KEYPAD_DASH", 74),          // KEY_KPMINUS
    ("KEYPAD_PLUS", 78),          // KEY_KPPLUS
    ("KEYPAD_ENTER", 96),         // KEY_KPENTER
    ("KEYPAD_FORWARD_SLASH", 98), // KEY_KPSLASH
    ("KEYPAD_PERIOD", 83),        // KEY_KPDOT
    ("VOLUME_UP", 115),           // KEY_VOLUMEUP
    ("VOLUME_DOWN", 114),         // KEY_VOLUMEDOWN
    ("MUTE", 113),                // KEY_MUTE
    ("PLAY", 164),                // KEY_PLAYPAUSE
    ("STOP", 166),                // KEY_STOPCD
    ("PREV_TRACK", 165),          // KEY_PREVIOUSSONG
    ("NEXT_TRACK", 163),          // KEY_NEXTSONG
];

/// Steam mouse_button name, Linux BTN_*.
pub const MOUSE_BUTTONS: [(&str, u16); 5] = [
    ("LEFT", 0x110),    // BTN_LEFT
    ("RIGHT", 0x111),   // BTN_RIGHT
    ("MIDDLE", 0x112),  // BTN_MIDDLE
    ("BACK", 0x113),    // BTN_SIDE
    ("FORWARD", 0x114), // BTN_EXTRA
];

/// Linux code for a Steam key.
pub fn key_code(name: &str) -> Option<u16> {
    lookup(&KEYS, name)
}

/// Linux code for a mouse button.
pub fn mouse_code(name: &str) -> Option<u16> {
    lookup(&MOUSE_BUTTONS, name)
}

fn lookup(table: &[(&str, u16)], name: &str) -> Option<u16> {
    table
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|&(_, c)| c)
}
