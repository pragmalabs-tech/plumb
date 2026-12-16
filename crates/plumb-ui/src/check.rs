//! A choice with its mark: a square that is on or off by itself, or a round one where picking
//! it ends the choice before. A note under the label says what it does.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::OnClick;
use crate::theme::theme;

#[derive(IntoElement)]
pub struct Check {
    id: SharedString,
    label: SharedString,
    note: Option<SharedString>,
    on: bool,
    round: bool,
    on_click: Option<OnClick>,
}

impl Check {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, on: bool) -> Self {
        Check {
            id: id.into(),
            label: label.into(),
            note: None,
            on,
            round: false,
            on_click: None,
        }
    }

    /// One of several, of which one is picked.
    pub fn round(mut self) -> Self {
        self.round = true;
        self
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
        let mark = div()
            .flex_none()
            .size(px(14.))
            .mt(px(2.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(if self.round { 7. } else { 3. }))
            .border_1()
            .border_color(if self.on { t.accent } else { t.border_strong })
            .text_size(px(10.))
            .text_color(t.bg_app)
            .when(self.on && !self.round, |d| d.bg(t.accent).child("✓"))
            .when(self.on && self.round, |d| {
                d.child(div().size(px(6.)).rounded(px(3.)).bg(t.accent))
            });
        div()
            .id(ElementId::Name(self.id))
            .debug_selector(move || id.to_string())
            .flex()
            .gap(px(8.))
            .px(px(6.))
            .py(px(3.))
            .rounded(px(4.))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(mark)
            .child(
                div()
                    // A short label keeps its width in a row of choices; a note wraps.
                    .map(|d| match self.note {
                        Some(_) => d.flex_1().min_w_0(),
                        None => d.flex_none(),
                    })
                    .text_size(px(13.))
                    .text_color(if self.on { t.text } else { t.text_muted })
                    .child(self.label)
                    .when_some(self.note, |d, n| {
                        d.child(
                            div()
                                // With its words, so a test can tell that they are shown.
                                .debug_selector({
                                    let n = n.clone();
                                    move || format!("{note_id}: {n}")
                                })
                                .text_size(px(12.))
                                .text_color(t.text_faint)
                                .child(n),
                        )
                    }),
            )
            .when_some(self.on_click, |d, f| {
                d.on_click(move |e, w, cx| f(e, w, cx))
            })
    }
}
