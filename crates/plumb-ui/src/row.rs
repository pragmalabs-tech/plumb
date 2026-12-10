//! A list or tree row: selected and hover backgrounds, an optional 2 px accent bar, an indent,
//! and a trailing badge.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::theme::theme;
use crate::tokens::size;
use crate::{OnClick, OnRightClick};

#[derive(IntoElement)]
pub struct Row {
    id: ElementId,
    depth: usize,
    selected: bool,
    accent: bool,
    children: Vec<AnyElement>,
    badge: Option<AnyElement>,
    on_click: Option<OnClick>,
    on_right_click: Option<OnRightClick>,
}

impl Row {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Row {
            id: id.into(),
            depth: 0,
            selected: false,
            accent: false,
            children: vec![],
            badge: None,
            on_click: None,
            on_right_click: None,
        }
    }

    pub fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// The selected-issue look: hover background with a 2 px accent bar on the left.
    pub fn accent(mut self, accent: bool) -> Self {
        self.accent = accent;
        self
    }

    pub fn badge(mut self, badge: impl IntoElement) -> Self {
        self.badge = Some(badge.into_any_element());
        self
    }

    /// Called for every click; `ClickEvent::click_count` tells a double-click.
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl Row {
    /// A right-click on the row, with where it happened (MENU-2).
    pub fn on_right_click(
        mut self,
        f: impl Fn(gpui_kit::Point<gpui_kit::Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_right_click = Some(Rc::new(f));
        self
    }
}

impl ParentElement for Row {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Row {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let hover = t.bg_hover_row;
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .min_h(px(24.))
            .pr(px(8.))
            .pl(px(8. + 14. * self.depth as f32))
            .text_size(px(13.))
            .text_color(t.text)
            .cursor_pointer()
            .when(self.selected && !self.accent, |d| d.bg(t.bg_selected))
            .when(self.accent, |d| {
                d.bg(t.bg_hover_row)
                    .border_l(px(size::ROW_ACCENT_BAR))
                    .border_color(t.accent)
            })
            .when(!self.selected && !self.accent, |d| {
                d.hover(move |s| s.bg(hover))
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(6.))
                    .overflow_hidden()
                    .children(self.children),
            )
            .children(self.badge)
            .when_some(self.on_click, |d, f| {
                d.on_click(move |e, w, cx| f(e, w, cx))
            })
            .when_some(self.on_right_click, |d, f| {
                d.on_mouse_down(gpui_kit::MouseButton::Right, move |e, w, cx| {
                    cx.stop_propagation();
                    f(e.position, w, cx)
                })
            })
    }
}
