//! Pressed keys to Steam key names.

use egui::{Key, Modifiers};

/// Steam key_press name for a key.
pub fn steam_key(key: Key) -> Option<&'static str> {
    use Key::*;
    Some(match key {
        A => "A",
        B => "B",
        C => "C",
        D => "D",
        E => "E",
        F => "F",
        G => "G",
        H => "H",
        I => "I",
        J => "J",
        K => "K",
        L => "L",
        M => "M",
        N => "N",
        O => "O",
        P => "P",
        Q => "Q",
        R => "R",
        S => "S",
        T => "T",
        U => "U",
        V => "V",
        W => "W",
        X => "X",
        Y => "Y",
        Z => "Z",
        Num0 => "0",
        Num1 => "1",
        Num2 => "2",
        Num3 => "3",
        Num4 => "4",
        Num5 => "5",
        Num6 => "6",
        Num7 => "7",
        Num8 => "8",
        Num9 => "9",
        F1 => "F1",
        F2 => "F2",
        F3 => "F3",
        F4 => "F4",
        F5 => "F5",
        F6 => "F6",
        F7 => "F7",
        F8 => "F8",
        F9 => "F9",
        F10 => "F10",
        F11 => "F11",
        F12 => "F12",
        Escape => "ESCAPE",
        Tab => "TAB",
        Space => "SPACE",
        Enter => "RETURN",
        Backspace => "BACKSPACE",
        Delete => "DELETE",
        Insert => "INSERT",
        Home => "HOME",
        End => "END",
        PageUp => "PAGE_UP",
        PageDown => "PAGE_DOWN",
        ArrowUp => "UP_ARROW",
        ArrowDown => "DOWN_ARROW",
        ArrowLeft => "LEFT_ARROW",
        ArrowRight => "RIGHT_ARROW",
        ShiftLeft => "LEFT_SHIFT",
        ShiftRight => "RIGHT_SHIFT",
        ControlLeft => "LEFT_CONTROL",
        ControlRight => "RIGHT_CONTROL",
        AltLeft => "LEFT_ALT",
        AltRight => "RIGHT_ALT",
        SuperLeft => "LEFT_WINDOWS",
        SuperRight => "RIGHT_WINDOWS",
        CapsLock => "CAPSLOCK",
        NumLock => "NUM_LOCK",
        ScrollLock => "SCROLL_LOCK",
        PrintScreen => "PRINT_SCREEN",
        Backtick => "BACK_TICK",
        Minus => "DASH",
        Equals => "EQUALS",
        OpenBracket => "LEFT_BRACKET",
        CloseBracket => "RIGHT_BRACKET",
        Backslash => "BACKSLASH",
        Semicolon => "SEMICOLON",
        Quote => "SINGLE_QUOTE",
        Comma => "COMMA",
        Period => "PERIOD",
        Slash => "FORWARD_SLASH",
        AudioVolumeUp => "VOLUME_UP",
        AudioVolumeDown => "VOLUME_DOWN",
        AudioVolumeMute => "MUTE",
        MediaPlayPause => "PLAY",
        MediaStop => "STOP",
        MediaTrackPrevious => "PREV_TRACK",
        MediaTrackNext => "NEXT_TRACK",
        _ => return None,
    })
}

/// Modifier pressed since last frame.
pub fn new_modifier(before: Modifiers, now: Modifiers) -> Option<&'static str> {
    if now.shift && !before.shift {
        Some("LEFT_SHIFT")
    } else if now.ctrl && !before.ctrl {
        Some("LEFT_CONTROL")
    } else if now.alt && !before.alt {
        Some("LEFT_ALT")
    } else {
        None
    }
}

/// Readable key name.
pub fn pretty(name: &str) -> String {
    match name {
        "RETURN" | "ENTER" => "Enter".into(),
        "ESCAPE" => "Esc".into(),
        "UP_ARROW" => "↑".into(),
        "DOWN_ARROW" => "↓".into(),
        "LEFT_ARROW" => "←".into(),
        "RIGHT_ARROW" => "→".into(),
        "LEFT_WINDOWS" => "Super".into(),
        "LEFT_CONTROL" => "Ctrl".into(),
        "LEFT_ALT" => "Alt".into(),
        "LEFT_SHIFT" => "Shift".into(),
        n if n.len() == 1 => n.into(),
        n => {
            let mut out = String::new();
            for (i, word) in n.split('_').enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                let mut c = word.chars();
                if let Some(f) = c.next() {
                    out.push(f);
                    out.extend(c.flat_map(char::to_lowercase));
                }
            }
            out
        }
    }
}
