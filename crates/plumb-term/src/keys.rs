//! Keystrokes to the bytes a terminal program expects (xterm conventions).

use gpui_kit::Keystroke;

/// The bytes for a key, or `None` for keys the terminal leaves to the app (⌘ shortcuts).
/// `app_cursor` is the DECCKM mode: arrows send `ESC O x` instead of `ESC [ x`.
pub fn to_bytes(k: &Keystroke, app_cursor: bool) -> Option<Vec<u8>> {
    let m = &k.modifiers;
    if m.platform {
        return None;
    }
    let arrow = |c: char| -> Vec<u8> {
        if m.alt {
            // Word movement, as macOS terminals do for ⌥←/⌥→.
            match c {
                'D' => return b"\x1bb".to_vec(),
                'C' => return b"\x1bf".to_vec(),
                _ => {}
            }
        }
        if m.shift || m.control {
            let code = 1 + u8::from(m.shift) + 4 * u8::from(m.control);
            return format!("\x1b[1;{code}{c}").into_bytes();
        }
        if app_cursor {
            format!("\x1bO{c}").into_bytes()
        } else {
            format!("\x1b[{c}").into_bytes()
        }
    };
    let bytes: Vec<u8> = match k.key.as_str() {
        "enter" => b"\r".to_vec(),
        "backspace" if m.alt => b"\x1b\x7f".to_vec(),
        "backspace" => b"\x7f".to_vec(),
        "tab" if m.shift => b"\x1b[Z".to_vec(),
        "tab" => b"\t".to_vec(),
        "escape" => b"\x1b".to_vec(),
        "up" => arrow('A'),
        "down" => arrow('B'),
        "right" => arrow('C'),
        "left" => arrow('D'),
        "home" => b"\x1b[H".to_vec(),
        "end" => b"\x1b[F".to_vec(),
        "pageup" => b"\x1b[5~".to_vec(),
        "pagedown" => b"\x1b[6~".to_vec(),
        "delete" => b"\x1b[3~".to_vec(),
        "space" if m.control => vec![0],
        key if m.control && key.chars().count() == 1 => {
            let c = key.chars().next()?.to_ascii_lowercase();
            match c {
                'a'..='z' => vec![c as u8 - b'a' + 1],
                '[' => vec![0x1b],
                '\\' => vec![0x1c],
                ']' => vec![0x1d],
                _ => return None,
            }
        }
        _ => {
            let text = k
                .key_char
                .clone()
                .or_else(|| (k.key == "space").then(|| " ".to_owned()))?;
            text.into_bytes()
        }
    };
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(s: &'static str) -> Keystroke {
        Keystroke::parse(s).expect("keystroke")
    }

    #[test]
    fn control_keys() {
        assert_eq!(to_bytes(&k("ctrl-c"), false), Some(vec![3]));
        assert_eq!(to_bytes(&k("enter"), false), Some(b"\r".to_vec()));
        assert_eq!(to_bytes(&k("up"), false), Some(b"\x1b[A".to_vec()));
        assert_eq!(to_bytes(&k("up"), true), Some(b"\x1bOA".to_vec()));
        assert_eq!(to_bytes(&k("cmd-v"), false), None);
    }
}
