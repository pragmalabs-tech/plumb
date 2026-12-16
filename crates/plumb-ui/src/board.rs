//! A board: columns side by side, each with a heading, a count and its cards. The caller says
//! what the columns are and which card is where; nothing here can move one.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use std::rc::Rc;

use crate::OnClick;
use crate::pill::Pill;
use crate::text::id_label;
use crate::theme::theme;
use crate::tokens::{Tone, size};

/// One card: an ID, a title, and a line that says what goes on.
#[derive(IntoElement)]
pub struct Card {
    id: SharedString,
    title: SharedString,
    says: SharedString,
    warn: bool,
}

impl Card {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        says: impl Into<SharedString>,
    ) -> Self {
        Card {
            id: id.into(),
            title: title.into(),
            says: says.into(),
            warn: false,
        }
    }

    /// The person has to do something: the line and the border stand out.
    pub fn warn(mut self, warn: bool) -> Self {
        self.warn = warn;
        self
    }
}

impl RenderOnce for Card {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let (id, says) = (self.id.clone(), self.says.clone());
        div()
            .debug_selector(move || format!("card-{id}"))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(8.))
            .py(px(7.))
            .bg(t.bg_panel)
            .border_1()
            .border_color(if self.warn { t.warn } else { t.border })
            .rounded(px(size::BUTTON_RADIUS))
            .child(id_label(self.id.clone(), cx).text_size(px(11.)).truncate())
            .child(div().line_clamp(2).child(self.title))
            .child(
                div()
                    // With its words, so a test can tell that they are shown.
                    .debug_selector(move || format!("{}: {says}", self.id))
                    .text_size(px(12.))
                    .text_color(if self.warn { t.warn } else { t.text_muted })
                    .child(self.says),
            )
    }
}

/// A column: its heading and count stay, and its cards scroll.
#[derive(IntoElement)]
pub struct Column {
    label: SharedString,
    tone: Tone,
    count: usize,
    cards: Vec<AnyElement>,
    more: Option<(SharedString, OnClick)>,
}

impl Column {
    pub fn new(label: impl Into<SharedString>, tone: Tone, count: usize) -> Self {
        Column {
            label: label.into(),
            tone,
            count,
            cards: Vec::new(),
            more: None,
        }
    }

    /// The column's last line, for the cards that aren't shown.
    pub fn more(
        mut self,
        label: impl Into<SharedString>,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.more = Some((label.into(), Rc::new(f)));
        self
    }
}

impl ParentElement for Column {
    fn extend(&mut self, cards: impl IntoIterator<Item = AnyElement>) {
        self.cards.extend(cards);
    }
}

impl RenderOnce for Column {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let hover = t.bg_hover_row;
        let name = self.label.clone();
        let count = format!("count-{name}-{}", self.count);
        let more_name = format!("more-{name}");
        div()
            .debug_selector(move || format!("column-{name}"))
            .flex_1()
            .min_w(px(size::BOARD_COLUMN_MIN))
            .h_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .child(Pill::new(self.label.clone(), self.tone))
                    .child(
                        div()
                            .debug_selector(move || count)
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_muted)
                            .child(self.count.to_string()),
                    ),
            )
            .child(
                div()
                    .id(ElementId::Name(format!("cards-{}", self.label).into()))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(self.cards)
                    .when_some(self.more, |d, (label, f)| {
                        d.child(
                            div()
                                .id(ElementId::Name(more_name.clone().into()))
                                .debug_selector(move || more_name)
                                .flex_none()
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(size::BUTTON_RADIUS))
                                .text_size(px(12.))
                                .text_color(t.text_muted)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .child(label)
                                .on_click(move |e, w, cx| f(e, w, cx)),
                        )
                    }),
            )
    }
}
