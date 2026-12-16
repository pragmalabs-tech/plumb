//! A right-click menu (MENU-4): a column of rows with one highlighted. No shadow (only the
//! hover card has one); a strong border separates it from what is under it. The caller keeps
//! the highlight and handles the keyboard, so the menu stays a plain view of its items.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::OnIndex;
use crate::theme::theme;

#[derive(Clone)]
pub struct MenuItem {
    pub label: SharedString,
    /// Drawn as a line above this item, to group items.
    pub separator_above: bool,
}

impl MenuItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        MenuItem {
            label: label.into(),
            separator_above: false,
        }
    }

    pub fn separated(mut self) -> Self {
        self.separator_above = true;
        self
    }
}

#[derive(IntoElement)]
pub struct Menu {
    id: ElementId,
    items: Vec<MenuItem>,
    highlight: Option<usize>,
    on_pick: Option<OnIndex>,
    on_highlight: Option<OnIndex>,
}

impl Menu {
    pub fn new(id: impl Into<ElementId>, items: Vec<MenuItem>) -> Self {
        Menu {
            id: id.into(),
            items,
            highlight: None,
            on_pick: None,
            on_highlight: None,
        }
    }

    pub fn highlight(mut self, ix: Option<usize>) -> Self {
        self.highlight = ix;
        self
    }

    /// A click on an item.
    pub fn on_pick(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }

    /// The mouse moved onto an item, so the keyboard continues from there.
    pub fn on_highlight(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_highlight = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Menu {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        div()
            .id(self.id)
            .min_w(px(180.))
            .py(px(4.))
            .flex()
            .flex_col()
            .rounded(px(5.))
            .bg(t.bg_panel)
            .border_1()
            .border_color(t.border_strong)
            .text_size(px(13.))
            .text_color(t.text)
            .children(self.items.into_iter().enumerate().map(|(i, item)| {
                let pick = self.on_pick.clone();
                let over = self.on_highlight.clone();
                let on = self.highlight == Some(i);
                let name = format!("item-{}", item.label);
                div()
                    .when(item.separator_above && i > 0, |d| {
                        d.mt(px(4.)).pt(px(4.)).border_t_1().border_color(t.border)
                    })
                    .child(
                        div()
                            .id(i)
                            .debug_selector(move || name)
                            .mx(px(4.))
                            .px(px(8.))
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .rounded(px(3.))
                            .cursor_pointer()
                            .when(on, |d| d.bg(t.bg_selected))
                            .child(item.label)
                            .when_some(over, |d, f| {
                                d.on_hover(move |hovered, w, cx| {
                                    if *hovered {
                                        f(i, w, cx)
                                    }
                                })
                            })
                            .when_some(pick, |d, f| d.on_click(move |_, w, cx| f(i, w, cx))),
                    )
            }))
    }
}

/// Moves a highlight with ↑ and ↓, wrapping at the ends (MENU-4).
pub fn step(highlight: Option<usize>, len: usize, down: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match (highlight, down) {
        (None, true) => 0,
        (None, false) => len - 1,
        (Some(i), true) => (i + 1) % len,
        (Some(i), false) => (i + len - 1) % len,
    })
}

#[cfg(test)]
mod tests {
    use super::step;

    #[test]
    fn arrows_wrap() {
        assert_eq!(step(None, 3, true), Some(0));
        assert_eq!(step(None, 3, false), Some(2));
        assert_eq!(step(Some(2), 3, true), Some(0));
        assert_eq!(step(Some(0), 3, false), Some(2));
        assert_eq!(step(None, 0, true), None);
    }
}
