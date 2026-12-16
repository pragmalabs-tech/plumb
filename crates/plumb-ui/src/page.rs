//! The parts of a page beside a view, as in `design/factory/`: the box that asks the person
//! something, a choice in it, a line that says how one thing went, and a line of facts.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, Div, ElementId, FontWeight, HighlightStyle, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, StrikethroughStyle,
    Styled, StyledText, Window, div, px, relative,
};

use crate::OnClick;
use crate::theme::{c, theme};
use crate::tokens::{color, size};

/// How a line in a list went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Went {
    Good,
    Bad,
    Now,
    Later,
}

/// The box that waits for the person, with what it's about at the top.
pub fn ask_box(title: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .flex()
        .flex_none()
        .flex_col()
        .gap(px(10.))
        .px(px(16.))
        .py(px(14.))
        .border_1()
        .border_color(theme(cx).warn)
        .rounded(px(size::BUTTON_RADIUS))
        .child(part_head(title))
}

/// One line of a list in a box.
pub fn point(what: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_none()
        .gap(px(10.))
        .child(div().flex_none().child("–"))
        .child(div().flex_1().min_w_0().child(what))
}

/// What something was, struck through, and what it is now. Either can be missing. `name` says
/// which part of it, when it isn't the whole.
pub fn before_and_now(name: &str, before: &str, now: &str, cx: &App) -> Div {
    let t = theme(cx);
    let line = |label: &str, what: &str, style: HighlightStyle| {
        let head = format!("{label}: {name}");
        let says = format!("{head}{what}");
        let style = (head.len()..says.len(), style);
        div()
            .debug_selector({
                let says = says.clone();
                move || says
            })
            .child(StyledText::new(says).with_highlights([style]))
    };
    let struck = HighlightStyle {
        strikethrough: Some(StrikethroughStyle {
            thickness: px(1.),
            color: None,
        }),
        ..Default::default()
    };
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::SEMIBOLD),
        ..Default::default()
    };
    div()
        .flex()
        .flex_none()
        .flex_col()
        .gap(px(3.))
        .when(!before.is_empty(), |d| {
            d.child(line("Before", before, struck).text_color(t.text_aside))
        })
        .when(!now.is_empty(), |d| d.child(line("Now", now, bold)))
}

/// The name of a part of the page.
pub fn part_head(text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .text_size(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

/// A word in the colour of how it went, with what it's about beside it. `width` is the word's, so
/// that a list lines up.
pub fn outcome(
    word: impl Into<SharedString>,
    went: Went,
    width: f32,
    what: impl IntoElement,
    cx: &App,
) -> Div {
    let t = theme(cx);
    let colour = match went {
        Went::Good => t.proven,
        Went::Bad => t.warn_text,
        Went::Now => t.link,
        Went::Later => t.text_quiet,
    };
    div()
        .flex()
        .flex_none()
        .gap(px(12.))
        .child(
            div()
                .flex_none()
                .w(px(width))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colour)
                .child(word.into()),
        )
        .child(div().flex_1().min_w_0().child(what))
}

/// What something is, and what it has for that.
pub fn fact(label: impl Into<SharedString>, is: impl IntoElement, cx: &App) -> Div {
    div()
        .flex()
        .flex_none()
        .gap(px(12.))
        .child(
            div()
                .flex_none()
                .w(px(104.))
                .text_color(theme(cx).text_quiet)
                .child(label.into()),
        )
        .child(div().flex_1().min_w_0().child(is))
}

/// One of a few answers, of which one is picked.
#[derive(IntoElement)]
pub struct Choice {
    id: SharedString,
    label: SharedString,
    note: Option<SharedString>,
    tag: Option<SharedString>,
    picked: bool,
    on_click: Option<OnClick>,
}

impl Choice {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, picked: bool) -> Self {
        Choice {
            id: id.into(),
            label: label.into(),
            note: None,
            tag: None,
            picked,
            on_click: None,
        }
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// A word beside the label that sets it apart, such as the one that is recommended.
    pub fn tag(mut self, tag: impl Into<SharedString>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Choice {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let (id, hover) = (self.id.clone(), t.bg_hover_row);
        let tag_of = id.clone();
        // Whether it's picked, so a test can tell that it's shown.
        let state = format!("{id} is {}", if self.picked { "on" } else { "off" });
        let ring = div()
            .debug_selector(move || state)
            .flex_none()
            .size(px(14.))
            .mt(px(3.))
            .rounded(px(7.));
        let ring = if self.picked {
            ring.border_4().border_color(t.accent)
        } else {
            ring.border_1().border_color(t.text_muted)
        };
        div()
            .id(ElementId::Name(self.id))
            .debug_selector(move || id.to_string())
            .flex()
            .flex_none()
            .items_start()
            .gap(px(12.))
            .px(px(12.))
            .py(px(10.))
            .border_1()
            .rounded(px(size::BUTTON_RADIUS))
            .line_height(relative(1.45))
            .cursor_pointer()
            .map(|d| {
                if self.picked {
                    d.border_color(t.accent).bg(c(color::BG_PICKED))
                } else {
                    d.border_color(t.border_strong).hover(move |s| s.bg(hover))
                }
            })
            .child(ring)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(10.))
                            .child(
                                div()
                                    .min_w_0()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.label),
                            )
                            .children(self.tag.map(|tag| {
                                let says = format!("{tag_of}: {tag}");
                                div()
                                    .debug_selector(move || says)
                                    .flex_none()
                                    .text_size(px(12.5))
                                    .text_color(t.link)
                                    .child(tag)
                            })),
                    )
                    .children(self.note.map(|n| div().text_color(t.text_soft).child(n))),
            )
            .when_some(self.on_click, |d, f| {
                d.on_click(move |e, w, cx| f(e, w, cx))
            })
    }
}
