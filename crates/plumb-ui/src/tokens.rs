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
    pub const BG_HOVER_ROW: Rgb = 0x252A36;
    pub const BORDER: Rgb = 0x2E3138;
    pub const BORDER_STRONG: Rgb = 0x383B43;
    pub const TEXT: Rgb = 0xE3E5E8;
    pub const TEXT_MUTED: Rgb = 0x9DA3AE;
    pub const TEXT_FAINT: Rgb = 0x6B7280;
    pub const ACCENT: Rgb = 0x8AB4F8;
    pub const LINK: Rgb = 0xAECBFA;
    pub const LINK_UNDERLINE: Rgb = 0x6B7FAF;
    pub const ID: Rgb = 0xF2B28A;
    pub const WARN: Rgb = 0xE8925A;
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
        }
    }
}

/// Sizes in logical pixels.
pub mod size {
    pub const TITLE_BAR: f32 = 36.;
    pub const TAB_STRIP: f32 = 32.;
    pub const STATUS_BAR: f32 = 24.;
    pub const PROJECT_PANEL: f32 = 240.;
    /// Narrower than this and the board scrolls sideways.
    pub const BOARD_COLUMN_MIN: f32 = 136.;
    /// The coloured left edge of a box in a graph.
    pub const GRAPH_EDGE: f32 = 3.;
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
