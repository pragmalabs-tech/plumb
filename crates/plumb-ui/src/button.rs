//! A button with a 4 px radius, 24 px high unless it's `tall`.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::OnClick;
use crate::theme::theme;
use crate::tokens::size;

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

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    kind: ButtonKind,
    keys: Option<SharedString>,
    height: Option<f32>,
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
            height: None,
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

    /// A taller button with larger text, as in the factory's screens (`design/factory/`). One
    /// with a single sign is square.
    pub fn tall(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// One of the top bar's buttons, as `design/factory/board.html` has them: 38 px high.
    pub fn bar(mut self) -> Self {
        self.bar = true;
        self.tall(38.)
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
        let (bg, fg, border, hover) = match self.kind {
            ButtonKind::Primary => (t.accent, t.bg_app, t.accent, t.link),
            ButtonKind::Default => (t.bg_chrome, t.text, t.border_strong, t.bg_hover_row),
            ButtonKind::Outline => (
                gpui_kit::transparent_black(),
                t.text,
                t.border_strong,
                t.bg_hover_row,
            ),
            ButtonKind::Call => (t.warn, t.bg_app, t.warn, t.warn_text),
            ButtonKind::Ghost if self.bar => (
                gpui_kit::transparent_black(),
                if self.on { t.text_strong } else { t.text_soft },
                gpui_kit::transparent_black(),
                t.bg_hover_row,
            ),
            ButtonKind::Ghost => (
                gpui_kit::transparent_black(),
                t.text_muted,
                gpui_kit::transparent_black(),
                t.bg_hover_row,
            ),
        };
        let bg = if self.on { t.bg_on } else { bg };
        let faint = t.text_faint;
        // The buttons of a page have larger words, and a clearer border than those of the top bar.
        let large = self.height.is_some_and(|h| h >= 38.);
        let border = if large && !self.bar && self.kind == ButtonKind::Outline {
            t.border_field
        } else {
            border
        };
        // There it's filled, and lighter than the page it's on.
        let bg = if large && self.kind == ButtonKind::Default && !self.on {
            t.border
        } else {
            bg
        };
        let primary = matches!(self.kind, ButtonKind::Primary | ButtonKind::Call);
        let (pad, weight) = match self.kind {
            ButtonKind::Outline if self.bar => (12., FontWeight::NORMAL),
            ButtonKind::Ghost | ButtonKind::Call if self.bar => (14., FontWeight::MEDIUM),
            _ if primary => (20., FontWeight::SEMIBOLD),
            _ => (16., FontWeight::MEDIUM),
        };
        let weight = if primary {
            FontWeight::SEMIBOLD
        } else {
            weight
        };
        let sign = self.label.chars().count() == 1;
        let mut b = div()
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
            .text_size(px(12.))
            .when_some(self.height, |d, h| {
                d.h(px(h))
                    .text_size(px(if sign { 16. } else { 13. }))
                    .when(sign, |d| d.w(px(h)).px_0().justify_center())
            })
            .when(large, |d| {
                d.text_size(px(14.)).px(px(pad)).font_weight(weight)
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
