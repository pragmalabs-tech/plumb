//! Something that is on or off by itself: a square with its mark, a label, and a note under it
//! that says what it is.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, px, relative,
};

use crate::OnClick;
use crate::theme::theme;

#[derive(IntoElement)]
pub struct Check {
    id: SharedString,
    label: SharedString,
    note: Option<SharedString>,
    on: bool,
    on_click: Option<OnClick>,
}

impl Check {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, on: bool) -> Self {
        Check {
            id: id.into(),
            label: label.into(),
            note: None,
            on,
            on_click: None,
        }
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Check {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let hover = t.bg_hover_row;
        let id = self.id.clone();
        let note_id = self.id.clone();
        // Whether it's on, so a test can tell that it's shown.
        let state = format!("{id} is {}", if self.on { "on" } else { "off" });
        let mark = div()
            .debug_selector(move || state)
            .flex_none()
            .size(px(18.))
            .mt(px(2.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(3.))
            .border_1()
            .border_color(if self.on { t.accent } else { t.border_field })
            .text_size(px(13.))
            .line_height(relative(1.))
            .font_weight(FontWeight::BOLD)
            .text_color(t.bg_app)
            .when(self.on, |d| d.bg(t.accent).child("✓"));
        div()
            .id(ElementId::Name(self.id))
            .debug_selector(move || id.to_string())
            .flex()
            .items_start()
            .gap(px(12.))
            .px(px(4.))
            .py(px(8.))
            .text_size(px(14.))
            .line_height(relative(1.5))
            .text_color(t.text)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(mark)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.label)
                    .when_some(self.note, |d, n| {
                        d.child(
                            div()
                                // With its words, so a test can tell that they are shown.
                                .debug_selector({
                                    let n = n.clone();
                                    move || format!("{note_id}: {n}")
                                })
                                .text_size(px(13.))
                                .text_color(t.text_quiet)
                                .child(n),
                        )
                    }),
            )
            .when_some(self.on_click, |d, f| {
                d.on_click(move |e, w, cx| f(e, w, cx))
            })
    }
}
