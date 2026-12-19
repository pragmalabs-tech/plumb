//! A field with one choice out of several, as in `design/factory/`: its name, and under it what
//! is picked. It doesn't hold the choices: a press says where to open a [`crate::Menu`] with them.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, Point, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, point, px,
};

use crate::OnRightClick;
use crate::theme::theme;

use crate::tokens::size;

/// As high as a button (LOOK-2).
const HEIGHT: f32 = size::BUTTON_HEIGHT;

#[derive(IntoElement)]
pub struct Select {
    label: SharedString,
    value: SharedString,
    on_open: Option<OnRightClick>,
}

impl Select {
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Select {
            label: label.into(),
            value: value.into(),
            on_open: None,
        }
    }

    /// A press on the field, with the place under it where the choices go.
    pub fn on_open(mut self, f: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Select {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let hover = t.bg_hover_row;
        let under = Rc::new(Cell::new(Point::default()));
        let seen = under.clone();
        let name = format!("select-{}", self.label);
        // With what is picked, so a test can tell that it's shown.
        let value = format!("{}: {}", self.label, self.value);
        let mut field = div()
            .id(ElementId::Name(name.clone().into()))
            .debug_selector(move || name)
            .relative()
            .h(px(HEIGHT))
            .min_w(px(90.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(10.))
            .border_1()
            .border_color(t.border_field)
            .rounded(px(4.))
            .bg(t.bg_chrome)
            .text_size(px(12.))
            .text_color(t.text)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(
                canvas(move |b, _, _| seen.set(b.bottom_left()), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
            .child(
                div()
                    .debug_selector(move || value)
                    .flex_1()
                    .whitespace_nowrap()
                    .child(self.value),
            )
            .child(div().text_size(px(12.)).pb(px(4.)).child("⌄"));
        if let Some(f) = self.on_open {
            field = field.on_click(move |_, w, cx| f(under.get() + point(px(0.), px(4.)), w, cx));
        }
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(4.))
            .text_size(px(12.))
            .text_color(t.text_soft)
            .child(self.label)
            .child(field)
    }
}
