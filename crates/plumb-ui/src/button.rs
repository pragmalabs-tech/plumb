//! A 24 px button with a 4 px radius.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::OnClick;
use crate::theme::theme;
use crate::tokens::size;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonKind {
    Primary,
    Default,
    Ghost,
}

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    kind: ButtonKind,
    keys: Option<SharedString>,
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
            ButtonKind::Ghost => (
                gpui_kit::transparent_black(),
                t.text_muted,
                gpui_kit::transparent_black(),
                t.bg_hover_row,
            ),
        };
        let faint = t.text_faint;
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
