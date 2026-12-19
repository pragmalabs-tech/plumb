//! A button with a 4 px radius, 24 px high with 12 px words of normal weight, as in the first
//! Plumb (LOOK-2). One with a single sign is square.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::OnClick;
use crate::theme::{Theme, theme};
use crate::tokens::{Tone, size};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonKind {
    Primary,
    Default,
    Ghost,
    /// Only its border and its words.
    Outline,
    /// Orange: something needs you.
    Call,
}

/// The size of a button's words, the same on every screen (LOOK-2).
pub const TEXT_SIZE: f32 = 12.;
/// Their weight: no button is bold, not even the one to press first.
pub const WEIGHT: FontWeight = FontWeight::NORMAL;

/// What a button is painted with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub bg: Hsla,
    pub fg: Hsla,
    pub border: Hsla,
    pub hover: Hsla,
}

/// A button's colours, from its kind, whether it's in the top bar, and whether it's on.
pub fn colors(kind: ButtonKind, bar: bool, on: bool, t: &Theme) -> Colors {
    let none = gpui_kit::transparent_black();
    let (bg, fg, border, hover) = match kind {
        ButtonKind::Primary => (t.accent, t.bg_app, t.accent, t.link),
        ButtonKind::Default => (t.bg_chrome, t.text, t.border_strong, t.bg_hover_row),
        ButtonKind::Outline => (none, t.text, t.border_strong, t.bg_hover_row),
        // Orange words on a dark tag, not a filled button (LOOK-2).
        ButtonKind::Call => {
            let (tag, words) = t.tone(Tone::Warn);
            (tag, words, tag, t.bg_hover_row)
        }
        ButtonKind::Ghost if bar => (
            none,
            if on { t.text_strong } else { t.text_soft },
            none,
            t.bg_hover_row,
        ),
        ButtonKind::Ghost => (none, t.text_muted, none, t.bg_hover_row),
    };
    let bg = if on { t.bg_on } else { bg };
    Colors {
        bg,
        fg,
        border,
        hover,
    }
}

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    kind: ButtonKind,
    keys: Option<SharedString>,
    bar: bool,
    on: bool,
    disabled: bool,
    on_click: Option<OnClick>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Button {
            id: id.into(),
            label: label.into(),
            kind: ButtonKind::Default,
            keys: None,
            bar: false,
            on: false,
            disabled: false,
            on_click: None,
        }
    }

    pub fn kind(mut self, kind: ButtonKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn primary(self) -> Self {
        self.kind(ButtonKind::Primary)
    }

    pub fn ghost(self) -> Self {
        self.kind(ButtonKind::Ghost)
    }

    /// A shortcut shown after the label, such as `↵` or `⌘⇧I`.
    pub fn keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.keys = Some(keys.into());
        self
    }

    /// One of the top bar's buttons. A ghost one has lighter words there, and brighter ones when
    /// it's on.
    pub fn bar(mut self) -> Self {
        self.bar = true;
        self
    }

    /// It's the one that is picked.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let Colors {
            bg,
            fg,
            border,
            hover,
        } = colors(self.kind, self.bar, self.on, t);
        let faint = t.text_faint;
        let sign = self.label.chars().count() == 1;
        // So that a test can find it: `button-` and its name.
        let name = match &self.id {
            ElementId::Name(n) => format!("button-{n}"),
            _ => "button".into(),
        };
        let mut b = div()
            .debug_selector(move || name)
            .id(self.id)
            .flex_none()
            .h(px(size::BUTTON_HEIGHT))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(size::BUTTON_RADIUS))
            .border_1()
            .border_color(border)
            .bg(bg)
            .text_color(fg)
            .text_size(px(TEXT_SIZE))
            .font_weight(WEIGHT)
            .when(sign, |d| {
                d.w(px(size::BUTTON_HEIGHT)).px_0().justify_center()
            })
            .child(self.label)
            .when_some(self.keys, |d, k| {
                d.child(
                    div()
                        .text_color(if self.kind == ButtonKind::Primary {
                            fg
                        } else {
                            faint
                        })
                        .child(k),
                )
            });
        if self.disabled {
            b = b.opacity(0.45);
        } else {
            b = b.cursor_pointer().hover(move |s| s.bg(hover));
            if let Some(f) = self.on_click {
                b = b.on_click(move |e, w, cx| f(e, w, cx));
            }
        }
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::c;
    use crate::tokens::color;

    /// LOOK-2: the count of what needs you is orange words on a dark tag, not a filled button.
    #[test]
    fn what_needs_you_is_orange_on_a_dark_tag() {
        let t = Theme::dark(&[]);
        let call = colors(ButtonKind::Call, true, false, &t);
        assert_eq!(call.fg, c(color::WARN));
        assert_eq!(call.bg, c(Tone::Warn.colors().0));
        assert!(call.bg.l < 0.2, "the tag is dark: {:?}", call.bg);
        assert_ne!(call.bg, call.fg);
    }

    /// LOOK-2: every button has 12 px words of normal weight.
    #[test]
    fn words_are_12_px_and_not_bold() {
        assert_eq!(TEXT_SIZE, 12.);
        assert_eq!(WEIGHT, FontWeight::NORMAL);
        assert_eq!(size::BUTTON_HEIGHT, 24.);
    }
}
