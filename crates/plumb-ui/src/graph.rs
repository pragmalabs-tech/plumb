//! A graph drawn as columns of boxes: the box itself at any zoom, and the lines between boxes.
//! The caller says where everything goes and what it means; nothing here knows either.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, Div, ElementId, FontWeight, Hsla, IndentAdjustment,
    InteractiveElement, IntoElement, LineFragment, ParentElement, PathBuilder, Pixels, Point,
    RenderOnce, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, canvas, div,
    fill, font, point, px, size as area,
};

use crate::OnClick;
use crate::pill::Pill;
use crate::text::tip;
use crate::theme::{c, theme};
use crate::tokens::{Hue, Tone};

/// Under this zoom words can't be read, so a box shows only its colours.
pub const WORDS: f32 = 0.4;

/// All text in a box is on lines of this height.
const LINE: f32 = 22.;
/// From the edge of a box to its text.
const SIDE: f32 = 11.;
const ID_SIZE: f32 = 12.;
const NAME_SIZE: f32 = 14.;
/// The serif is a little smaller to the eye.
const SERIF_SIZE: f32 = 15.;
const ROW_SIZE: f32 = 12.5;
const TEXT_SIZE: f32 = 13.5;
/// The text under a name ends in "…" after this many lines. The name itself is always whole.
const TEXT_LINES: usize = 5;

/// How many lines a box of this width needs at most: its ID, all of its name, and the text under
/// it. For who places the boxes.
pub fn lines_in(width: f32, name: &str, serif: bool, text: Option<&str>) -> usize {
    // The thickest border is 2 px on each side.
    let room = width - 4. - 2. * SIDE;
    let size = if serif { SERIF_SIZE } else { NAME_SIZE };
    let text = text.map_or(0, |s| wrapped(s, room, TEXT_SIZE).min(TEXT_LINES));
    1 + wrapped(name, room, size) + text
}

/// How many lines a box of this width has for its ID and all of its name in the serif, measured in
/// the font itself, so none is to spare.
pub fn serif_lines(width: f32, name: &str, cx: &App) -> usize {
    let mut f = font(theme(cx).prose_font.clone());
    f.weight = FontWeight::SEMIBOLD;
    // A pixel less, because letters are placed on whole pixels at some zooms.
    let room = px(width - 4. - 2. * SIDE - 1.);
    let mut wrapper = cx.text_system().line_wrapper(f, px(SERIF_SIZE));
    let text = [LineFragment::text(name)];
    let turns = wrapper.wrap_line(&text, room, IndentAdjustment::default());
    2 + turns.count()
}

/// How tall a box with this many lines is at zoom 1.
pub fn height_of(lines: usize) -> f32 {
    lines as f32 * LINE + 20.
}

/// How many lines a text takes at most. Letters are counted a little wider than the interface
/// font has them, so a box can have a line to spare and never one too few.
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

/// A line under a box's name: one of its parts and how that is.
pub struct Part {
    pub id: SharedString,
    pub text: SharedString,
    /// In words, and whether it's good.
    pub state: Option<(SharedString, bool)>,
}

/// One box, as large as its parent: an ID with a state at its right, and under it the name and
/// more lines.
#[derive(IntoElement)]
pub struct Node {
    id: SharedString,
    /// What shows as the ID, when that isn't the ID itself.
    label: Option<SharedString>,
    title: SharedString,
    hue: Hue,
    serif: bool,
    text: Option<SharedString>,
    parts: Vec<Part>,
    pill: Option<(SharedString, Tone)>,
    chosen: bool,
    faint: bool,
    zoom: f32,
    tip: Option<SharedString>,
    controls: Vec<AnyElement>,
    on_click: Option<OnClick>,
}

impl Node {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>, hue: Hue) -> Self {
        Node {
            id: id.into(),
            label: None,
            title: title.into(),
            hue,
            serif: false,
            text: None,
            parts: vec![],
            pill: None,
            chosen: false,
            faint: false,
            zoom: 1.,
            tip: None,
            controls: vec![],
            on_click: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The name in the serif.
    pub fn serif(mut self) -> Self {
        self.serif = true;
        self
    }

    /// A few lines under the name.
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn part(mut self, part: Part) -> Self {
        self.parts.push(part);
        self
    }

    /// The state in words. [`Tone::Call`] gives the whole box a thick border too.
    pub fn pill(mut self, label: impl Into<SharedString>, tone: Tone) -> Self {
        self.pill = Some((label.into(), tone));
        self
    }

    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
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

    /// Something to press. It takes the place of the state while the mouse is on the box, and
    /// while the box is chosen.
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
        let (bg, fg) = t.hue(self.hue);
        let name = self.id.clone();
        let one_line = |d: Div| d.min_w_0().truncate();
        let mono = |d: Div| {
            d.font_family(t.mono_font.clone())
                .text_size(px(ID_SIZE * z))
        };
        let calls = matches!(self.pill, Some((_, Tone::Call)));
        let dot = self.pill.as_ref().map(|(_, tone)| c(tone.dot()));
        // With its words and its tone, so a test can tell what is shown.
        let pill = self.pill.map(|(label, tone)| {
            let says = format!("{}: {label} {tone:?}", self.id);
            div()
                .debug_selector(move || says)
                .flex_none()
                .child(Pill::new(label, tone).strong().zoom(z))
        });
        let group = SharedString::from(format!("in-{name}"));
        let controls = (!self.controls.is_empty()).then(|| {
            div()
                .absolute()
                .top_0()
                .right_0()
                .size_full()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(4. * z))
                .bg(bg)
                .when(!self.chosen, |d| {
                    d.opacity(0.).group_hover(group.clone(), |s| s.opacity(1.))
                })
                .children(self.controls)
        });
        // The name too, for a test.
        let called = format!("{name} is {}", self.title);
        let (font, size) = if self.serif {
            (t.prose_font.clone(), SERIF_SIZE)
        } else {
            (t.ui_font.clone(), NAME_SIZE)
        };
        let parts = self.parts.into_iter().map(|p| {
            let says = format!("{} is {}", p.id, p.text);
            div()
                .flex()
                .flex_none()
                .debug_selector(move || says)
                .gap(px(8. * z))
                .text_size(px(ROW_SIZE * z))
                .text_color(t.text_soft)
                .child(
                    mono(div())
                        .flex_none()
                        .text_color(t.text_quiet)
                        .child(p.id.clone()),
                )
                .child(one_line(div()).flex_1().child(p.text))
                .children(p.state.map(|(state, good)| {
                    let says = format!("{}: {state}", p.id);
                    div()
                        .debug_selector(move || says)
                        .flex_none()
                        .text_color(if good { t.proven } else { t.text_quiet })
                        .child(state)
                }))
        });
        let text = self.text.map(|s| {
            div()
                .flex_none()
                .line_clamp(TEXT_LINES)
                .text_ellipsis()
                .text_size(px(TEXT_SIZE * z))
                .text_color(t.text_soft)
                .child(s)
        });
        let edge = box_edge(fg, self.chosen, calls);
        box_frame(format!("node-{name}"), z, bg, edge, self.chosen || calls)
            .group(group)
            .when(self.faint, |d| d.opacity(0.4))
            .when(z < WORDS, |d| {
                // Too small for words: the state is only a spot of its colour.
                d.children(dot.map(|dot| {
                    div()
                        .absolute()
                        .top(px(8. * z))
                        .right(px(8. * z))
                        .w(px(80. * z))
                        .h(px(20. * z))
                        .rounded(px(10. * z))
                        .bg(dot)
                }))
            })
            .when(z >= WORDS, |d| {
                d.flex_col()
                    .justify_center()
                    .px(px(SIDE * z))
                    .line_height(px(LINE * z))
                    .text_color(t.text_strong)
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .h(px(LINE * z))
                            .gap(px(8. * z))
                            .child(
                                mono(one_line(div()))
                                    .flex_1()
                                    .text_color(fg)
                                    .child(self.label.unwrap_or(self.id)),
                            )
                            .child(
                                div()
                                    .relative()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .h_full()
                                    .when(controls.is_some(), |d| d.min_w(px(52. * z)))
                                    .justify_end()
                                    .children(pill)
                                    .children(controls),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .debug_selector(move || called)
                            .font_family(font)
                            .text_size(px(size * z))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.title),
                    )
                    .children(text)
                    .children(parts)
            })
            .when_some(self.tip, |d, s| d.tooltip(tip(s)))
            .when_some(self.on_click, |d, f| {
                d.cursor_pointer()
                    .when(!self.chosen && !calls, |d| {
                        d.hover(move |s| s.border_color(fg))
                    })
                    .on_click(move |e, w, cx| f(e, w, cx))
            })
    }
}

/// White when it's chosen, the call's colour when the person has to act, else its own.
fn box_edge(own: Hsla, chosen: bool, calls: bool) -> Hsla {
    if chosen {
        c(0xFFFFFF)
    } else if calls {
        c(Tone::Call.colors().0)
    } else {
        Hsla { a: 0.53, ..own }
    }
}

fn box_frame(name: String, z: f32, bg: Hsla, edge: Hsla, thick: bool) -> Stateful<Div> {
    div()
        .id(ElementId::Name(name.clone().into()))
        .debug_selector(move || name)
        .relative()
        .size_full()
        .flex()
        .overflow_hidden()
        .bg(bg)
        .border(px(if thick { (2. * z).max(1.5) } else { 1. }))
        .border_color(edge)
        .rounded(px(5. * z.min(1.)))
}

/// The box for what there is no room for: dashed, with how many and what they are.
pub fn more_box(
    name: String,
    label: String,
    what: String,
    hue: Hue,
    chosen: bool,
    z: f32,
    cx: &App,
) -> Stateful<Div> {
    let t = theme(cx);
    let (_, fg) = t.hue(hue);
    let edge = if chosen { c(0xFFFFFF) } else { fg };
    let says = label.clone();
    let hover = t.bg_panel;
    box_frame(name, z, t.bg_editor, edge, chosen)
        .when(!chosen, |d| d.border_dashed())
        .items_center()
        .gap(px(12. * z))
        .px(px(SIDE * z))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .when(z >= WORDS, |d| {
            d.child(
                div()
                    .debug_selector(move || says)
                    .flex_none()
                    .text_size(px(NAME_SIZE * z))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.text_strong)
                    .child(label),
            )
            .child(
                div()
                    .min_w_0()
                    .text_size(px(ROW_SIZE * z))
                    .line_height(px(17. * z))
                    .text_color(t.text_aside)
                    .child(what),
            )
        })
}

/// A line between two boxes, from edge to edge, measured from the top left of the [`lines`]. Its
/// corners are square.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Line {
    /// From the right of a box to the left of the one it holds.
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
pub fn lines(lines: Vec<Line>, zoom: f32, cx: &App) -> impl IntoElement {
    let t = theme(cx);
    let (quiet, strong) = (t.holds, t.text_quiet);
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            for l in &lines {
                paint(l, zoom, b.origin, quiet, strong, window);
            }
        },
    )
    .absolute()
    .size_full()
}

fn paint(l: &Line, z: f32, o: Point<Pixels>, quiet: Hsla, strong: Hsla, window: &mut Window) {
    let at = |(x, y): (f32, f32)| point(o.x + px(x), o.y + px(y));
    let thick = (2. * z).max(1.);
    // From `from` to `mid`, along it, and on to `to`.
    let mut path = |from: (f32, f32), mid: f32, to: (f32, f32), colour: Hsla| {
        let mut bar = |x1: f32, y1: f32, x2: f32, y2: f32| {
            let (x, y) = (x1.min(x2) - thick / 2., y1.min(y2) - thick / 2.);
            let long = area(px((x1 - x2).abs() + thick), px((y1 - y2).abs() + thick));
            window.paint_quad(fill(Bounds::new(at((x, y)), long), colour));
        };
        bar(from.0, from.1, mid, from.1);
        bar(mid, from.1, mid, to.1);
        bar(mid, to.1, to.0, to.1);
    };
    match *l {
        Line::Holds { from, to } => path(from, (from.0 + to.0) / 2., to, quiet),
        Line::Arrow { from, to, out } => {
            let side = out.signum();
            let edge = if out < 0. {
                from.0.min(to.0)
            } else {
                from.0.max(to.0)
            };
            let head = to.0 + 8. * z * side;
            path(from, edge + out, (head, to.1), strong);
            let half = 5. * z;
            let head = [
                (to.0 + z * side, to.1),
                (head + z * side, to.1 - half),
                (head + z * side, to.1 + half),
            ];
            let mut tip = PathBuilder::fill();
            tip.add_polygon(&head.map(at), true);
            if let Ok(tip) = tip.build() {
                window.paint_path(tip, strong);
            }
        }
    }
}
