//! A board: columns side by side, each with a heading, a count, who has it and its cards. The caller says
//! what the columns are and which card is where; nothing here can move one.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
    relative,
};

use std::rc::Rc;

use crate::OnClick;
use crate::text::mono;
use crate::theme::{c, theme};
use crate::tokens::{Hue, Tone, size};

/// One card: an ID, a title, and a line that says what goes on.
#[derive(IntoElement)]
pub struct Card {
    id: SharedString,
    hue: Hue,
    title: SharedString,
    says: SharedString,
    call: bool,
    chosen: bool,
    on_click: Option<OnClick>,
}

impl Card {
    pub fn new(
        id: impl Into<SharedString>,
        hue: Hue,
        title: impl Into<SharedString>,
        says: impl Into<SharedString>,
    ) -> Self {
        Card {
            id: id.into(),
            hue,
            title: title.into(),
            says: says.into(),
            call: false,
            chosen: false,
            on_click: None,
        }
    }

    /// Its page is open.
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    /// It's the person's turn: the line and the border stand out.
    pub fn call(mut self, call: bool) -> Self {
        self.call = call;
        self
    }
}

impl RenderOnce for Card {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let (id, says) = (self.id.clone(), self.says.clone());
        let hover = t.bg_hover_row;
        let border = match (self.chosen, self.call) {
            (true, _) => gpui_kit::white(),
            (_, true) => t.warn,
            _ => t.border_strong,
        };
        div()
            .id(ElementId::Name(format!("card-{id}").into()))
            .debug_selector(move || format!("card-{id}"))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(5.))
            .p(px(10.))
            .bg(if self.chosen {
                t.bg_selected
            } else {
                t.bg_chrome
            })
            .border_1()
            .border_color(border)
            .rounded(px(size::BUTTON_RADIUS))
            .text_size(px(13.5))
            .line_height(relative(1.4))
            .child(mono(self.id.clone(), cx).text_color(t.hue(self.hue).1))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .line_clamp(3)
                    .child(self.title),
            )
            .child(
                div()
                    // With its words, so a test can tell that they are shown.
                    .debug_selector(move || format!("{}: {says}", self.id))
                    .text_size(px(12.5))
                    .text_color(if self.call { t.warn_text } else { t.text_aside })
                    .child(self.says),
            )
            .when_some(self.on_click, |d, f| {
                d.cursor_pointer()
                    .when(!self.chosen, |d| d.hover(move |s| s.bg(hover)))
                    .on_click(move |e, w, cx| f(e, w, cx))
            })
    }
}

/// A column: its heading, with who has what is in it, stays; its cards scroll.
#[derive(IntoElement)]
pub struct Column {
    label: SharedString,
    who: SharedString,
    tone: Tone,
    count: usize,
    cards: Vec<AnyElement>,
    more: Option<(SharedString, OnClick)>,
}

impl Column {
    pub fn new(
        label: impl Into<SharedString>,
        who: impl Into<SharedString>,
        tone: Tone,
        count: usize,
    ) -> Self {
        Column {
            label: label.into(),
            who: who.into(),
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
                    .flex_none()
                    .px(px(4.))
                    .pb(px(8.))
                    .border_b_3()
                    .border_color(c(self.tone.dot()))
                    .line_height(relative(1.5))
                    .child(
                        div()
                            .debug_selector(move || count)
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("{} {}", self.label, self.count)),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(t.text_quiet)
                            .truncate()
                            .child(self.who),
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
                    .gap(px(8.))
                    .children(self.cards)
                    .when_some(self.more, |d, (label, f)| {
                        d.child(
                            div()
                                .id(ElementId::Name(more_name.clone().into()))
                                .debug_selector(move || more_name)
                                .flex_none()
                                .min_h(px(40.))
                                .px(px(10.))
                                .flex()
                                .items_center()
                                .border_1()
                                .border_dashed()
                                .border_color(t.holds)
                                .rounded(px(size::BUTTON_RADIUS))
                                .text_size(px(13.5))
                                .font_weight(FontWeight::MEDIUM)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .child(label)
                                .on_click(move |e, w, cx| f(e, w, cx)),
                        )
                    }),
            )
    }
}

/// The line over a board: who speaks, and what they say.
pub fn says(who: impl Into<SharedString>, words: impl Into<SharedString>, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .flex_none()
        .flex()
        // Beside the first line: GPUI's baseline of several lines is the last one's.
        .items_start()
        .gap(px(12.))
        .px(px(14.))
        .py(px(10.))
        .rounded(px(size::BUTTON_RADIUS))
        .bg(t.bg_chrome)
        .text_size(px(14.))
        .line_height(relative(1.5))
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.link)
                .child(who.into()),
        )
        .child(div().flex_1().min_w_0().child(words.into()))
}

/// One thing an agent has in hand, in a list as wide as the page: an ID, a title, and what goes
/// on under them.
pub fn work(
    id: impl Into<SharedString>,
    hue: Hue,
    title: impl Into<SharedString>,
    says: impl Into<SharedString>,
    good: bool,
    cx: &App,
) -> Div {
    let t = theme(cx);
    let (id, says) = (id.into(), says.into());
    let name = format!("work-{id}: {says}");
    div()
        // With its words, so a test can tell that they are shown.
        .debug_selector(move || name)
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(2.))
        .px(px(12.))
        .py(px(10.))
        .border_1()
        .border_color(t.border_strong)
        .rounded(px(size::BUTTON_RADIUS))
        .bg(t.bg_panel)
        .text_size(px(14.))
        // The height that Inter's own lines have, as the design leaves them.
        .line_height(relative(1.19))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(14.))
                .child(
                    mono(id, cx)
                        .flex_none()
                        .text_size(px(12.5))
                        .text_color(t.hue(hue).1),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(title.into()),
                ),
        )
        .child(
            div()
                .text_color(if good { t.proven } else { t.text_soft })
                .child(says),
        )
}
