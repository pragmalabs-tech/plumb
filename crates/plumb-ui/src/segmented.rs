//! A segmented control: the view switcher and `Rendered | Source`. Disabled items show a
//! "later" tooltip and can't be clicked.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::OnIndex;
use crate::text::tip;
use crate::theme::theme;

#[derive(Clone)]
pub struct Segment {
    pub label: SharedString,
    /// A count after the label, such as `Issues 9`.
    pub badge: Option<SharedString>,
    /// `Some(tooltip)` makes the segment disabled.
    pub disabled: Option<SharedString>,
}

impl Segment {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Segment {
            label: label.into(),
            badge: None,
            disabled: None,
        }
    }

    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    pub fn disabled(mut self, why: impl Into<SharedString>) -> Self {
        self.disabled = Some(why.into());
        self
    }
}

#[derive(IntoElement)]
pub struct Segmented {
    id: ElementId,
    items: Vec<Segment>,
    selected: usize,
    on_select: Option<OnIndex>,
}

impl Segmented {
    pub fn new(id: impl Into<ElementId>, items: Vec<Segment>, selected: usize) -> Self {
        Segmented {
            id: id.into(),
            items,
            selected,
            on_select: None,
        }
    }

    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Segmented {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx).clone();
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .h(px(24.))
            .p(px(2.))
            .gap(px(2.))
            .rounded(px(4.))
            .bg(t.bg_app)
            .border_1()
            .border_color(t.border)
            .children(self.items.into_iter().enumerate().map(|(i, s)| {
                let on = i == self.selected && s.disabled.is_none();
                let hover = t.bg_hover_row;
                div()
                    .id(i)
                    .h_full()
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .rounded(px(3.))
                    .text_size(px(12.))
                    .text_color(if on { t.text } else { t.text_muted })
                    .when(on, |d| d.bg(t.bg_chrome))
                    .child(s.label.clone())
                    .when_some(s.badge.clone(), |d, b| {
                        d.child(div().text_color(t.warn).child(b))
                    })
                    .map(|d| match (&s.disabled, self.on_select.clone()) {
                        (Some(why), _) => d.opacity(0.45).tooltip(tip(why.clone())),
                        (None, Some(f)) => d
                            .cursor_pointer()
                            .when(!on, |d| d.hover(move |st| st.bg(hover)))
                            .on_click(move |_, w, cx| f(i, w, cx)),
                        (None, None) => d,
                    })
            }))
    }
}
