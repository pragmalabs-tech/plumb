//! Design tokens from `design/README.md`. The one place colours and sizes are written down.
//! `theme` (M2) turns these into GPUI colours.

/// An sRGB colour as `0xRRGGBB`.
pub type Rgb = u32;

pub mod color {
    use super::Rgb;

    pub const BG_APP: Rgb = 0x111214;
    pub const BG_EDITOR: Rgb = 0x191A1D;
    pub const BG_PANEL: Rgb = 0x1E2024;
    pub const BG_CHROME: Rgb = 0x232529;
    pub const BG_SELECTED: Rgb = 0x2A3550;
    /// Around a picture of the result.
    pub const PICTURE: Rgb = 0xE9EBEF;
    /// The answer that is picked.
    pub const BG_PICKED: Rgb = 0x1F2A44;
    pub const BG_HOVER_ROW: Rgb = 0x252A36;
    pub const BORDER: Rgb = 0x2E3138;
    pub const BORDER_STRONG: Rgb = 0x383B43;
    /// Around something to choose or type in.
    pub const BORDER_FIELD: Rgb = 0x4A4E58;
    pub const TEXT: Rgb = 0xE3E5E8;
    pub const TEXT_MUTED: Rgb = 0x9DA3AE;
    pub const TEXT_FAINT: Rgb = 0x6B7280;
    pub const ACCENT: Rgb = 0x8AB4F8;
    pub const LINK: Rgb = 0xAECBFA;
    pub const LINK_UNDERLINE: Rgb = 0x6B7FAF;
    pub const ID: Rgb = 0xF2B28A;
    pub const WARN: Rgb = 0xE8925A;
    /// Small words that call the person, on a card.
    pub const WARN_TEXT: Rgb = 0xF0A878;
    /// Names on a coloured box.
    pub const TEXT_STRONG: Rgb = 0xF1F2F4;
    /// Text beside a name, such as a spec's title.
    pub const TEXT_SOFT: Rgb = 0xC5C9D0;
    /// A paragraph on a page.
    pub const TEXT_PROSE: Rgb = 0xD5D8DD;
    /// A sentence beside a name.
    pub const TEXT_ASIDE: Rgb = 0xB8BDC7;
    /// Text beside that, such as a spec's ID.
    pub const TEXT_QUIET: Rgb = 0xA9AFBA;
    pub const PROVEN: Rgb = 0x9FD3A8;
    /// A button that is on.
    pub const BG_ON: Rgb = 0x3B3F4A;
    /// What holds what, in a graph.
    pub const HOLDS: Rgb = 0x5A606B;
}

/// A pill's colours. The app maps statuses to tones; this crate knows only tones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Idea,
    Agreed,
    Built,
    Live,
    /// For statuses a repo adds itself.
    Neutral,
    /// Issues and clashes.
    Warn,
    /// Whose turn something is, as `design/factory/` has it. Filled, so it calls the person.
    Call,
    /// Someone else is at work.
    Busy,
    /// Nothing happens yet.
    Rest,
    /// It's finished.
    Good,
}

impl Tone {
    /// `(background, foreground)`.
    pub const fn colors(self) -> (Rgb, Rgb) {
        match self {
            Tone::Idea | Tone::Neutral => (0x26282D, 0xC5C9D0),
            Tone::Agreed => (0x1F2A44, 0xAECBFA),
            Tone::Built => (0x2A2140, 0xD6C8F7),
            Tone::Live => (0x1B2A20, 0x9FD3A8),
            Tone::Warn => (0x3A2618, color::WARN),
            Tone::Call => (color::WARN, color::BG_APP),
            Tone::Busy => (0x2B4272, 0xD3E2FC),
            Tone::Rest => (0x3B3F48, 0xE3E5E8),
            Tone::Good => (0x24482F, 0xBFE8C8),
        }
    }

    /// For a dot, which has no words on it.
    pub const fn dot(self) -> Rgb {
        match self {
            Tone::Busy => 0x5B86D6,
            Tone::Rest => 0x7A808C,
            Tone::Good => 0x5FA873,
            Tone::Call => color::WARN,
            _ => self.colors().1,
        }
    }
}

/// What kind of thing a box or an ID is. The app says which kind has which hue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hue {
    Grey,
    Purple,
    Blue,
    Green,
}

impl Hue {
    /// `(background of a box, its ID and heading)`.
    pub const fn colors(self) -> (Rgb, Rgb) {
        match self {
            Hue::Grey => (0x2C2E33, color::TEXT_STRONG),
            Hue::Purple => (0x2B2340, 0xC3ABF5),
            Hue::Blue => (0x1B2943, 0x8AB4F8),
            Hue::Green => (0x142D2D, 0x5CC8C2),
        }
    }
}

/// Sizes in logical pixels.
pub mod size {
    /// The first Plumb's, with the factory's parts in it (LOOK-2).
    pub const TITLE_BAR: f32 = 36.;
    pub const TAB_STRIP: f32 = 32.;
    pub const STATUS_BAR: f32 = 24.;
    pub const PROJECT_PANEL: f32 = 240.;
    /// Narrower than this and the board scrolls sideways.
    pub const BOARD_COLUMN_MIN: f32 = 164.;
    pub const DOCK_MIN: f32 = 300.;
    /// The dock can take up to this share of the window (SHELL-10).
    pub const DOCK_MAX_SHARE: f32 = 0.5;
    pub const BUTTON_HEIGHT: f32 = 24.;
    pub const BUTTON_RADIUS: f32 = 4.;
    pub const PILL_RADIUS: f32 = 9.;
    pub const ROW_ACCENT_BAR: f32 = 2.;
    pub const HOVER_DELAY_MS: u64 = 300;

    /// The dock width to use when `wanted` is asked for in a window `window_w` wide: at least
    /// [`DOCK_MIN`], at most half the window (never less than the minimum).
    pub fn dock_width(wanted: f32, window_w: f32) -> f32 {
        let max = (window_w * DOCK_MAX_SHARE).max(DOCK_MIN);
        wanted.clamp(DOCK_MIN, max)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_dock_goes_from_300_px_to_half_the_window() {
            assert_eq!(dock_width(900., 1440.), 720.);
            assert_eq!(dock_width(100., 1440.), 300.);
            assert_eq!(dock_width(500., 1440.), 500.);
            // A narrow window still gets the minimum.
            assert_eq!(dock_width(500., 500.), 300.);
        }
    }
}

/// Each role lists fonts in order of preference; the theme uses the first one installed.
pub mod font {
    pub const UI: &str = ".SystemUIFont";
    pub const UI_CHOICES: &[&str] = &["Inter", ".SystemUIFont"];
    pub const MONO_CHOICES: &[&str] = &[
        "JetBrains Mono",
        "JetBrainsMono Nerd Font Mono",
        "JetBrainsMono Nerd Font",
        "SF Mono",
        "Menlo",
    ];
    pub const PROSE_CHOICES: &[&str] = &[
        "Source Serif 4",
        "Source Serif Pro",
        "New York",
        "Charter",
        "Georgia",
    ];
    pub const UI_SIZE: f32 = 13.;
    pub const CAPTION_SIZE: f32 = 11.;
    pub const MONO: &str = "JetBrains Mono";
    pub const MONO_SIZE: f32 = 12.;
    pub const PROSE: &str = "Source Serif 4";
    pub const PROSE_SIZE: f32 = 15.;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_matches_idea() {
        assert_eq!(Tone::Neutral.colors(), Tone::Idea.colors());
    }
}
