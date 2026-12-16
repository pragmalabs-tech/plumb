//! The theme: `tokens` as GPUI colours, plus the fonts that are installed. A GPUI `Global`.

use gpui_kit::{App, Global, Hsla, SharedString, rgb};

use crate::tokens::{Hue, Rgb, Tone, color, font};

pub fn c(x: Rgb) -> Hsla {
    rgb(x).into()
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub bg_app: Hsla,
    pub bg_editor: Hsla,
    pub bg_panel: Hsla,
    pub bg_chrome: Hsla,
    pub bg_selected: Hsla,
    pub bg_hover_row: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub border_field: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_faint: Hsla,
    pub accent: Hsla,
    pub link: Hsla,
    pub link_underline: Hsla,
    pub id: Hsla,
    pub warn: Hsla,
    pub warn_text: Hsla,
    pub text_strong: Hsla,
    pub text_soft: Hsla,
    pub text_prose: Hsla,
    pub text_aside: Hsla,
    pub text_quiet: Hsla,
    pub proven: Hsla,
    pub bg_on: Hsla,
    pub holds: Hsla,
    /// Selected text: the accent at 30%, over the text.
    pub selection: Hsla,
    pub ui_font: SharedString,
    pub mono_font: SharedString,
    pub prose_font: SharedString,
}

impl Global for Theme {}

fn pick(choices: &[&str], installed: &[String]) -> SharedString {
    choices
        .iter()
        .find(|c| installed.iter().any(|i| i == *c))
        .or(choices.last())
        .map_or_else(|| SharedString::from(font::UI), |c| SharedString::from(*c))
}

impl Theme {
    /// The dark theme, the only one in v1. `installed` is the list of font family names.
    pub fn dark(installed: &[String]) -> Theme {
        Theme {
            bg_app: c(color::BG_APP),
            bg_editor: c(color::BG_EDITOR),
            bg_panel: c(color::BG_PANEL),
            bg_chrome: c(color::BG_CHROME),
            bg_selected: c(color::BG_SELECTED),
            bg_hover_row: c(color::BG_HOVER_ROW),
            border: c(color::BORDER),
            border_strong: c(color::BORDER_STRONG),
            border_field: c(color::BORDER_FIELD),
            text: c(color::TEXT),
            text_muted: c(color::TEXT_MUTED),
            text_faint: c(color::TEXT_FAINT),
            accent: c(color::ACCENT),
            link: c(color::LINK),
            link_underline: c(color::LINK_UNDERLINE),
            id: c(color::ID),
            warn: c(color::WARN),
            warn_text: c(color::WARN_TEXT),
            text_strong: c(color::TEXT_STRONG),
            text_soft: c(color::TEXT_SOFT),
            text_prose: c(color::TEXT_PROSE),
            text_aside: c(color::TEXT_ASIDE),
            text_quiet: c(color::TEXT_QUIET),
            proven: c(color::PROVEN),
            bg_on: c(color::BG_ON),
            holds: c(color::HOLDS),
            selection: {
                let mut s = c(color::ACCENT);
                s.a = 0.3;
                s
            },
            ui_font: pick(font::UI_CHOICES, installed),
            mono_font: pick(font::MONO_CHOICES, installed),
            prose_font: pick(font::PROSE_CHOICES, installed),
        }
    }

    /// `(background, foreground)` of a tone.
    pub fn tone(&self, tone: Tone) -> (Hsla, Hsla) {
        let (bg, fg) = tone.colors();
        (c(bg), c(fg))
    }

    /// `(background, foreground)` of a kind of thing.
    pub fn hue(&self, hue: Hue) -> (Hsla, Hsla) {
        let (bg, fg) = hue.colors();
        (c(bg), c(fg))
    }
}

/// Installs the theme. Call once at start, before any window opens.
pub fn init(cx: &mut App) {
    let installed = cx.text_system().all_font_names();
    cx.set_global(Theme::dark(&installed));
}

pub fn theme(cx: &App) -> &Theme {
    cx.global::<Theme>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_first_installed_font() {
        let t = Theme::dark(&["Menlo".into(), "Georgia".into(), "New York".into()]);
        assert_eq!(t.mono_font.as_ref(), "Menlo");
        assert_eq!(t.prose_font.as_ref(), "New York");
        assert_eq!(t.ui_font.as_ref(), ".SystemUIFont");
    }
}
