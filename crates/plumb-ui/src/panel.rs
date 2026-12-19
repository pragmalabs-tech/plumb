//! The top of a page beside a view, as in `design/factory/`: the ID in its kind's colour, the
//! state, the name in the serif, the file, and a button that closes it.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, FontWeight, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::pill::Pill;
use crate::theme::theme;
use crate::tokens::{Hue, Tone, font};
use crate::{Button, ButtonKind, OnClick, tip};

#[derive(IntoElement)]
pub struct PanelHead {
    id: SharedString,
    hue: Hue,
    title: SharedString,
    file: SharedString,
    pill: Option<(SharedString, Tone)>,
    on_file: Option<OnClick>,
    on_source: Option<OnClick>,
    on_close: Option<OnClick>,
    source_mark: Option<AnyElement>,
    file_mark: Option<AnyElement>,
}

impl PanelHead {
    pub fn new(
        id: impl Into<SharedString>,
        hue: Hue,
        title: impl Into<SharedString>,
        file: impl Into<SharedString>,
    ) -> Self {
        PanelHead {
            id: id.into(),
            hue,
            title: title.into(),
            file: file.into(),
            pill: None,
            on_file: None,
            on_source: None,
            on_close: None,
            source_mark: None,
            file_mark: None,
        }
    }

    pub fn pill(mut self, label: impl Into<SharedString>, tone: Tone) -> Self {
        self.pill = Some((label.into(), tone));
        self
    }

    /// Opens the file to read: its name becomes a link.
    pub fn on_file(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_file = Some(Rc::new(f));
        self
    }

    /// Opens the file itself.
    pub fn on_source(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_source = Some(Rc::new(f));
        self
    }

    /// Drawn over the Source button, so that the app can find it there.
    pub fn source_mark(mut self, mark: Option<AnyElement>) -> Self {
        self.source_mark = mark;
        self
    }

    /// Drawn over the file's name, when it's a link.
    pub fn file_mark(mut self, mark: Option<AnyElement>) -> Self {
        self.file_mark = mark;
        self
    }

    pub fn on_close(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for PanelHead {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let mono = || div().min_w_0().font_family(t.mono_font.clone());
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        mono()
                            .truncate()
                            .text_size(px(font::MONO_SIZE))
                            .text_color(t.hue(self.hue).1)
                            .child(self.id),
                    )
                    .children(self.pill.map(|(l, tone)| Pill::new(l, tone).strong()))
                    .child(div().flex_1())
                    .when_some(self.on_close, |d, f| {
                        d.child(
                            div()
                                .id("panel-close-tip")
                                .flex_none()
                                .tooltip(tip("Close · Esc"))
                                .child(
                                    Button::new("panel-close", "✕")
                                        .ghost()
                                        .on_click(move |e, w, cx| f(e, w, cx)),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .font_family(t.prose_font.clone())
                    .text_size(px(16.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        mono()
                            .flex_1()
                            .text_size(px(font::MONO_SIZE))
                            .text_color(t.text_quiet)
                            .map(|d| match self.on_file {
                                Some(f) => d.child(
                                    div()
                                        .id("panel-file")
                                        .debug_selector(|| "panel-file".into())
                                        .relative()
                                        .children(self.file_mark)
                                        .cursor_pointer()
                                        .hover(|s| s.underline())
                                        .on_click(move |e, w, cx| f(e, w, cx))
                                        .child(self.file),
                                ),
                                None => d.child(self.file),
                            }),
                    )
                    .when_some(self.on_source, |d, f| {
                        d.child(
                            div()
                                .debug_selector(|| "panel-source".into())
                                .relative()
                                .flex_none()
                                .children(self.source_mark)
                                .child(
                                    Button::new("panel-source", "Source")
                                        .kind(ButtonKind::Outline)
                                        .on_click(move |e, w, cx| f(e, w, cx)),
                                ),
                        )
                    }),
            )
    }
}
