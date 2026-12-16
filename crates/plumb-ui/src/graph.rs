//! A graph drawn as columns of boxes: the box itself at any zoom, and the lines between boxes.
//! The caller says where everything goes and what it means; nothing here knows either.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, ElementId, FontWeight, Hsla, InteractiveElement,
    IntoElement, ParentElement, PathBuilder, Pixels, Point, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, canvas, div, fill, point, px, size as area,
};

use crate::OnClick;
use crate::pill::Pill;
use crate::text::tip;
use crate::theme::theme;
use crate::tokens::{Tone, size};

/// Under this zoom words can't be read, so a box shows only its colour.
pub const WORDS: f32 = 0.4;

/// The text under a card's title ends in "…" after this many lines. The title itself is always
/// whole.
const TEXT_LINES: usize = 6;

/// How tall a card of this width is at zoom 1 with all of its title, for who places the boxes.
pub fn card_height(width: f32, title: &str, text: Option<&str>, note: bool) -> f32 {
    // Without the border and the padding, as `render` has them.
    let room = width - 2. - 20.;
    let title = 2. + 17. * wrapped(title, room, 13.) as f32;
    let text = text.map_or(0., |s| {
        2. + 16. * wrapped(s, room, 12.).min(TEXT_LINES) as f32
    });
    let note = if note { 2. + 14. } else { 0. };
    2. + 14. + 16. + title + text + note
}

/// How many lines a text takes at most. Letters are counted a little wider than the interface
/// font has them, so a card can have a line to spare and never one too few.
fn wrapped(text: &str, room: f32, size: f32) -> usize {
    let wide = |c: char| size * if (c as u32) < 0x2000 { 0.6 } else { 1.2 };
    let (mut lines, mut at) = (1, 0.);
    for word in text.split_inclusive(' ') {
        let w: f32 = word.chars().map(wide).sum();
        if at > 0. && at + w > room {
            lines += 1;
            at = 0.;
        }
        // A word longer than a line goes on to the next.
        for c in word.chars() {
            if at > 0. && at + wide(c) > room {
                lines += 1;
                at = 0.;
            }
            at += wide(c);
        }
    }
    lines
}

/// One box, as large as its parent: an ID and a title on one line, or with `card` under each
/// other with room for more.
#[derive(IntoElement)]
pub struct Node {
    id: SharedString,
    title: SharedString,
    /// Before the ID, such as a place in an order.
    lead: Option<SharedString>,
    /// Under the title of a card.
    note: Option<SharedString>,
    text: Option<SharedString>,
    pill: Option<(SharedString, Tone)>,
    card: bool,
    chosen: bool,
    joined: bool,
    faint: bool,
    zoom: f32,
    tip: Option<SharedString>,
    controls: Vec<AnyElement>,
    on_click: Option<OnClick>,
}

impl Node {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Node {
            id: id.into(),
            title: title.into(),
            lead: None,
            note: None,
            text: None,
            pill: None,
            card: false,
            chosen: false,
            joined: false,
            faint: false,
            zoom: 1.,
            tip: None,
            controls: vec![],
            on_click: None,
        }
    }

    pub fn card(mut self) -> Self {
        self.card = true;
        self
    }

    pub fn lead(mut self, lead: impl Into<SharedString>) -> Self {
        self.lead = Some(lead.into());
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// A few lines under the title of a card.
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// The state in words, in a colour that the left edge has too.
    pub fn pill(mut self, label: impl Into<SharedString>, tone: Tone) -> Self {
        self.pill = Some((label.into(), tone));
        self
    }

    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    /// A line joins it to the chosen one.
    pub fn joined(mut self, joined: bool) -> Self {
        self.joined = joined;
        self
    }

    /// Steps back, so the chosen one and what it's joined to stand out.
    pub fn faint(mut self, faint: bool) -> Self {
        self.faint = faint;
        self
    }

    pub fn zoom(mut self, zoom: f32) -> Self {
        self.zoom = zoom;
        self
    }

    pub fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(tip.into());
        self
    }

    /// Something to press, at the end of the first line.
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.controls.push(control.into_any_element());
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Node {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let z = self.zoom;
        let words = z >= WORDS;
        let hover = t.bg_hover_row;
        let edge = self.pill.as_ref().map(|(_, tone)| t.tone(*tone).1);
        let name = self.id.clone();
        let one_line = |d: gpui_kit::Div| d.min_w_0().truncate();
        // The title too, for a test.
        let called = format!("{name} is {}", self.title);
        let id = one_line(div())
            .font_family(t.mono_font.clone())
            .text_size(px(11. * z))
            .text_color(t.id)
            .child(self.id.clone());
        let lead = self.lead.map(|l| {
            div()
                .flex_none()
                .text_size(px(12. * z))
                .text_color(t.text_muted)
                .child(l)
        });
        // With its words and its tone, so a test can tell what is shown.
        let pill = self.pill.map(|(label, tone)| {
            let says = format!("{}: {label} {tone:?}", self.id);
            div()
                .debug_selector(move || says)
                .flex_none()
                .child(Pill::new(label, tone).zoom(z))
        });
        div()
            .id(ElementId::Name(format!("node-{name}").into()))
            .debug_selector(move || format!("node-{name}"))
            .size_full()
            .flex()
            .overflow_hidden()
            .bg(if self.chosen {
                t.bg_selected
            } else if self.card {
                t.bg_chrome
            } else {
                t.bg_panel
            })
            .border_1()
            .border_color(if self.chosen {
                t.accent
            } else if self.joined {
                t.link_underline
            } else {
                t.border
            })
            .rounded(px(size::BUTTON_RADIUS * z.min(1.)))
            .when(self.faint, |d| d.opacity(0.4))
            .children(edge.map(|c| {
                let w = (size::GRAPH_EDGE * z).max(size::GRAPH_EDGE);
                div().flex_none().w(px(w)).h_full().bg(c)
            }))
            .map(|d| {
                if !words {
                    return d;
                }
                if !self.card {
                    return d.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(8. * z))
                            .px(px(8. * z))
                            .child(div().flex_none().w(px(86. * z)).child(id))
                            .child(
                                one_line(div())
                                    .debug_selector(move || called)
                                    .flex_1()
                                    .text_size(px(13. * z))
                                    .child(self.title.clone()),
                            )
                            .children(pill),
                    );
                }
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2. * z))
                        .px(px(10. * z))
                        .py(px(7. * z))
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .h(px(16. * z))
                                .gap(px(6. * z))
                                .children(lead)
                                .child(id.flex_1())
                                .children(self.controls),
                        )
                        .child(
                            div()
                                .flex_none()
                                .debug_selector(move || called)
                                .text_size(px(13. * z))
                                .line_height(px(17. * z))
                                .font_weight(FontWeight::MEDIUM)
                                .child(self.title.clone()),
                        )
                        .children(self.text.map(|s| {
                            div()
                                .flex_none()
                                .line_clamp(TEXT_LINES)
                                .text_ellipsis()
                                .text_size(px(12. * z))
                                .line_height(px(16. * z))
                                .text_color(t.text_muted)
                                .child(s)
                        }))
                        .children(self.note.map(|s| {
                            one_line(div())
                                .flex_none()
                                .text_size(px(11. * z))
                                .line_height(px(14. * z))
                                .text_color(t.text_muted)
                                .child(s)
                        })),
                )
            })
            .when_some(self.tip, |d, s| d.tooltip(tip(s)))
            .when_some(self.on_click, |d, f| {
                d.cursor_pointer()
                    .when(!self.chosen, |d| d.hover(move |s| s.bg(hover)))
                    .on_click(move |e, w, cx| f(e, w, cx))
            })
    }
}

/// A line between two boxes, from edge to edge, measured from the top left of the [`lines`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Line {
    /// From the right of a box to the left of the one it holds, with square corners.
    Holds { from: (f32, f32), to: (f32, f32) },
    /// An arrow between two boxes of one column, around their left side or their right.
    Arrow {
        from: (f32, f32),
        to: (f32, f32),
        /// How far it goes out: to the left when it's negative.
        out: f32,
    },
}

/// Draws the lines over the whole of its parent.
pub fn lines(lines: Vec<Line>, cx: &App) -> impl IntoElement {
    let t = theme(cx);
    let (quiet, strong) = (t.border_strong, t.accent);
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            for l in &lines {
                paint(l, b.origin, quiet, strong, window);
            }
        },
    )
    .absolute()
    .size_full()
}

fn paint(l: &Line, o: Point<Pixels>, quiet: Hsla, strong: Hsla, window: &mut Window) {
    let at = |(x, y): (f32, f32)| point(o.x + px(x), o.y + px(y));
    match *l {
        Line::Holds { from, to } => {
            let mid = (from.0 + to.0) / 2.;
            let (top, bottom) = (from.1.min(to.1), from.1.max(to.1));
            let mut bar = |x: f32, y: f32, w: f32, h: f32| {
                window.paint_quad(fill(Bounds::new(at((x, y)), area(px(w), px(h))), quiet));
            };
            bar(from.0, from.1, mid - from.0, 1.);
            bar(mid, top, 1., bottom - top + 1.);
            bar(mid, to.1, to.0 - mid, 1.);
        }
        Line::Arrow { from, to, out } => {
            let mut line = PathBuilder::stroke(px(1.5));
            line.move_to(at(from));
            line.cubic_bezier_to(
                at(to),
                at((from.0 + out * 4. / 3., from.1)),
                at((to.0 + out * 4. / 3., to.1)),
            );
            let side = 7. * out.signum();
            let head = [to, (to.0 + side, to.1 - 4.), (to.0 + side, to.1 + 4.)];
            let mut tip = PathBuilder::fill();
            tip.add_polygon(&head.map(at), true);
            for path in [line.build(), tip.build()].into_iter().flatten() {
                window.paint_path(path, strong);
            }
        }
    }
}
