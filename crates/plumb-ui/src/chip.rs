//! A removable chip: context files in the Fix tab, the terminal's context.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::OnClick;
use crate::theme::theme;

#[derive(IntoElement)]
pub struct Chip {
    id: ElementId,
    label: SharedString,
    on_remove: Option<OnClick>,
}

impl Chip {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Chip {
            id: id.into(),
            label: label.into(),
            on_remove: None,
        }
    }

    pub fn on_remove(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Chip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let hover = t.text;
        div()
            .id(self.id)
            .flex_none()
            .h(px(22.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(4.))
            .bg(t.bg_chrome)
            .border_1()
            .border_color(t.border_strong)
            .font_family(t.mono_font.clone())
            .text_size(px(12.))
            .text_color(t.text)
            .child(self.label)
            .when_some(self.on_remove, |d, f| {
                d.child(
                    div()
                        .id("remove")
                        .text_color(t.text_faint)
                        .cursor_pointer()
                        .hover(move |s| s.text_color(hover))
                        .child("×")
                        .on_click(move |e, w, cx| f(e, w, cx)),
                )
            })
    }
}
