//! plumb-term: a terminal widget (architecture §8.1). PTY and grid come from
//! alacritty_terminal; drawing is GPUI. Zed's terminal crates are GPL: read them, copy nothing.
//!
//! The app touches the terminal only through these two hooks, so the widget stays
//! generic and knows nothing about intent.

mod keys;
mod scrollbar;
mod select;
mod terminal;

use std::ops::Range;

pub use keys::{MouseModes, Wheel, to_bytes, wheel};
pub use terminal::{Copy, Paste, Terminal, TerminalEvent, TerminalOptions, TerminalStyle, keymap};

/// Sees each word as it is finished, before the keys reach the PTY.
/// Plumb uses it for `@ID` → `@path:line` (RULE-REAL-SHELL: the only rewrite).
pub trait InputFilter {
    /// `word` is the text typed since the last whitespace; `terminator` is the space or
    /// Enter that ended it. Returns the replacement to send instead of `word`, if any.
    fn on_word(&self, word: &str, terminator: char) -> Option<String>;
}

/// Finds links in one visible line of output (IDs, `path:line`).
pub trait LinkDetector {
    fn find(&self, line: &str) -> Vec<Found>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Byte range in the line.
    pub range: Range<usize>,
    /// What to open on ⌘-click. Opaque to the terminal.
    pub target: String,
}
