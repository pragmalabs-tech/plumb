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

/// What the mouse wheel does, given what the program running in the terminal asked for
/// (TERM-8). Real terminals behave the same way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wheel {
    /// Bytes for the program: wheel reports when it asked for the mouse, or arrow keys in
    /// a full-screen program that didn't.
    Send(Vec<u8>),
    /// Scroll the terminal's own history.
    History,
}

/// The program's mouse wishes, from the terminal modes it set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MouseModes {
    /// Any of the xterm mouse-reporting modes (1000, 1002, 1003).
    pub report: bool,
    /// SGR encoding (1006), which has no limit on the column and row.
    pub sgr: bool,
    /// The alternate screen: a full-screen program such as `less` or `vim`.
    pub alt_screen: bool,
    /// Wheel as arrow keys on the alternate screen (1007).
    pub alternate_scroll: bool,
    pub app_cursor: bool,
}

/// `lines` is positive for up. `col` and `row` are 0-based cells under the mouse. Shift
/// always scrolls the history, so the person can still read back while a program holds the
/// mouse.
pub fn wheel(m: MouseModes, lines: i32, col: usize, row: usize, shift: bool) -> Wheel {
    if lines == 0 || shift {
        return Wheel::History;
    }
    let n = lines.unsigned_abs() as usize;
    if m.report {
        let button = if lines > 0 { 64u8 } else { 65u8 };
        let one = if m.sgr {
            format!("\x1b[<{button};{};{}M", col + 1, row + 1).into_bytes()
        } else {
            // The old encoding: each value plus 32, so cells past 223 can't be named.
            let c = u8::try_from(col.min(222) + 33).unwrap_or(255);
            let r = u8::try_from(row.min(222) + 33).unwrap_or(255);
            vec![0x1b, b'[', b'M', button + 32, c, r]
        };
        return Wheel::Send(one.repeat(n));
    }
    if m.alt_screen && m.alternate_scroll {
        let c = if lines > 0 { 'A' } else { 'B' };
        let one = if m.app_cursor {
            format!("\x1bO{c}")
        } else {
            format!("\x1b[{c}")
        };
        return Wheel::Send(one.repeat(3 * n).into_bytes());
    }
    Wheel::History
}

#[cfg(test)]
mod wheel_tests {
    use super::*;

    #[test]
    fn a_program_that_asked_for_the_mouse_gets_wheel_reports() {
        let m = MouseModes {
            report: true,
            sgr: true,
            ..Default::default()
        };
        assert_eq!(
            wheel(m, 2, 4, 9, false),
            Wheel::Send(b"\x1b[<64;5;10M\x1b[<64;5;10M".to_vec())
        );
        assert_eq!(
            wheel(m, -1, 0, 0, false),
            Wheel::Send(b"\x1b[<65;1;1M".to_vec())
        );
        let old = MouseModes {
            report: true,
            ..Default::default()
        };
        assert_eq!(
            wheel(old, 1, 0, 0, false),
            Wheel::Send(vec![0x1b, b'[', b'M', 96, 33, 33])
        );
    }

    #[test]
    fn a_full_screen_program_without_the_mouse_gets_arrows() {
        let m = MouseModes {
            alt_screen: true,
            alternate_scroll: true,
            ..Default::default()
        };
        assert_eq!(
            wheel(m, -1, 0, 0, false),
            Wheel::Send(b"\x1b[B\x1b[B\x1b[B".to_vec())
        );
    }

    #[test]
    fn the_shell_and_shift_scroll_the_history() {
        assert_eq!(wheel(MouseModes::default(), 3, 0, 0, false), Wheel::History);
        let m = MouseModes {
            report: true,
            sgr: true,
            ..Default::default()
        };
        assert_eq!(wheel(m, 3, 0, 0, true), Wheel::History);
    }
}
