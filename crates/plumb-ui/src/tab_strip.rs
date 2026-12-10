//! A 32 px tab strip: main tabs, dock tabs, terminal tabs. The active tab has the editor
//! background and a 2 px accent underline.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::OnIndex;
use crate::theme::theme;
use crate::tokens::size;

#[derive(Clone)]
pub struct TabItem {
    pub label: SharedString,
    pub closable: bool,
    /// Draws a dot: unsaved changes.
    pub dirty: bool,
}

impl TabItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        TabItem {
            label: label.into(),
            closable: false,
            dirty: false,
        }
    }

    pub fn closable(mut self) -> Self {
        self.closable = true;
        self
    }

    pub fn dirty(mut self, dirty: bool) -> Self {
        self.dirty = dirty;
        self
    }
}

#[derive(IntoElement)]
pub struct TabStrip {
    id: ElementId,
    tabs: Vec<TabItem>,
    active: Option<usize>,
    on_select: Option<OnIndex>,
    on_right_click: Option<crate::OnIndexRightClick>,
    on_close: Option<OnIndex>,
    trailing: Vec<AnyElement>,
}

impl TabStrip {
    pub fn new(id: impl Into<ElementId>, tabs: Vec<TabItem>, active: Option<usize>) -> Self {
        TabStrip {
            id: id.into(),
            tabs,
            active,
            on_select: None,
            on_right_click: None,
            on_close: None,
            trailing: vec![],
        }
    }

    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// A right-click on a tab, with where it happened (MENU-1).
    pub fn on_right_click(
        mut self,
        f: impl Fn(usize, gpui_kit::Point<gpui_kit::Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_right_click = Some(Rc::new(f));
        self
    }

    pub fn on_close(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    /// Elements after the tabs, right-aligned (such as a `+` button).
    pub fn trailing(mut self, el: impl IntoElement) -> Self {
        self.trailing.push(el.into_any_element());
        self
    }
}

impl RenderOnce for TabStrip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx).clone();
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .h(px(size::TAB_STRIP))
            .bg(t.bg_panel)
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .id("tabs")
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_x_scroll()
                    .children(self.tabs.into_iter().enumerate().map(|(i, tab)| {
                        let on = self.active == Some(i);
                        let select = self.on_select.clone();
                        let close = self.on_close.clone();
                        let right = self.on_right_click.clone();
                        div()
                            .id(i)
                            .flex_none()
                            .h_full()
                            .px(px(12.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .border_r_1()
                            .border_color(t.border)
                            .text_size(px(12.))
                            .cursor_pointer()
                            .text_color(if on { t.text } else { t.text_muted })
                            .when(on, |d| {
                                d.bg(t.bg_editor).border_b_2().border_color(t.accent)
                            })
                            .child(tab.label)
                            .when(tab.dirty, |d| {
                                d.child(div().text_color(t.text_muted).child("●"))
                            })
                            .when_some(select, |d, f| d.on_click(move |_, w, cx| f(i, w, cx)))
                            .when_some(right, |d, f| {
                                d.on_mouse_down(gpui_kit::MouseButton::Right, move |e, w, cx| {
                                    cx.stop_propagation();
                                    f(i, e.position, w, cx)
                                })
                            })
                            .when(tab.closable, |d| {
                                let faint = t.text_faint;
                                let hover = t.text;
                                d.child(
                                    div()
                                        .id("close")
                                        .text_color(faint)
                                        .hover(move |s| s.text_color(hover))
                                        .child("×")
                                        .when_some(close, |d, f| {
                                            d.on_click(move |_, w, cx| {
                                                cx.stop_propagation();
                                                f(i, w, cx)
                                            })
                                        }),
                                )
                            })
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .px(px(6.))
                    .children(self.trailing),
            )
    }
}
