//! Runs of text with a style and an optional link, for rendered Markdown, the hover card and
//! the Links tab. Links get a dotted-look underline (a thin underline in the link-underline
//! colour; GPUI has no dotted style), broken links a wavy orange one.

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::{
    App, ElementId, Font, FontFeatures, FontStyle, FontWeight, Hsla, InteractiveText, IntoElement,
    ParentElement, Pixels, Point, RenderOnce, SharedString, Styled, StyledText, TextRun,
    UnderlineStyle, Window, div, font, px, relative,
};

use crate::select_text::{OnHover, OnLink, SelectText, Selectable};
use crate::theme::{Theme, theme};

/// How a span looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Look {
    #[default]
    Plain,
    /// A parsed link: link colour, dotted-look underline.
    Link,
    /// A link that doesn't resolve: wavy orange underline.
    Broken,
    /// An ID being defined (not a link): mono, ID colour.
    Id,
    /// Inline code: mono.
    Code,
    /// A how-word or other warning inside text: wavy orange underline, normal colour.
    Warn,
}

#[derive(Clone, Debug, Default)]
pub struct Span {
    /// Byte range in the text.
    pub range: Range<usize>,
    pub bold: bool,
    pub italic: bool,
    pub look: Look,
    /// A soft highlight behind the text (the flash after navigating).
    pub highlight: bool,
    /// Passed to the click and hover handlers.
    pub link: Option<usize>,
}

/// The text's own font, size and colour.
#[derive(Clone, Debug)]
pub struct TextBase {
    pub family: SharedString,
    pub size: Pixels,
    pub color: Hsla,
    pub weight: FontWeight,
    /// Line height as a multiple of the size.
    pub line_height: f32,
}

impl TextBase {
    pub fn ui(cx: &App) -> Self {
        let t = theme(cx);
        TextBase {
            family: t.ui_font.clone(),
            size: px(13.),
            color: t.text,
            weight: FontWeight::NORMAL,
            line_height: 1.45,
        }
    }

    pub fn prose(cx: &App) -> Self {
        let t = theme(cx);
        TextBase {
            family: t.prose_font.clone(),
            size: px(15.),
            color: t.text,
            weight: FontWeight::NORMAL,
            line_height: 1.55,
        }
    }

    pub fn mono(cx: &App) -> Self {
        let t = theme(cx);
        TextBase {
            family: t.mono_font.clone(),
            size: px(12.),
            color: t.text,
            weight: FontWeight::NORMAL,
            line_height: 1.5,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = px(size);
        self
    }

    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = weight;
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = color;
        self
    }
}

#[derive(IntoElement)]
pub struct RichText {
    id: ElementId,
    text: SharedString,
    spans: Vec<Span>,
    colors: Vec<(Range<usize>, Hsla)>,
    base: TextBase,
    on_click: Option<OnLink>,
    on_hover: Option<OnHover>,
    select: Option<Selectable>,
}

impl RichText {
    pub fn new(
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        spans: Vec<Span>,
        base: TextBase,
    ) -> Self {
        RichText {
            id: id.into(),
            text: text.into(),
            spans,
            colors: vec![],
            base,
            on_click: None,
            on_hover: None,
            select: None,
        }
    }

    /// Syntax colours under the spans: they colour plain and code text, never a link,
    /// an ID or a broken link, which keep their own colour.
    pub fn colors(mut self, colors: Vec<(Range<usize>, Hsla)>) -> Self {
        self.colors = colors;
        self
    }

    /// Called with the span's `link` when a link is clicked.
    pub fn on_click(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    /// Joins the window's text selection (READ-12): the text can be dragged over, copied,
    /// and what it has selected is written to `sel.picked`.
    pub fn selectable(mut self, sel: Selectable) -> Self {
        self.select = Some(sel);
        self
    }

    /// Called with the hovered span's `link` (or `None`) and the mouse position.
    pub fn on_hover(
        mut self,
        f: impl Fn(Option<usize>, Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }
}

fn run_for(
    len: usize,
    span: Option<&Span>,
    syntax: Option<Hsla>,
    base: &TextBase,
    t: &Theme,
) -> TextRun {
    let mut f: Font = font(base.family.clone());
    f.weight = base.weight;
    let mut color = syntax.unwrap_or(base.color);
    let mut underline = None;
    let mut background_color = None;
    if let Some(s) = span {
        if s.bold {
            f.weight = FontWeight::SEMIBOLD;
        }
        if s.italic {
            f.style = FontStyle::Italic;
        }
        match s.look {
            Look::Plain => {}
            Look::Link => {
                color = t.link;
                underline = Some(UnderlineStyle {
                    thickness: px(1.),
                    color: Some(t.link_underline),
                    wavy: false,
                });
            }
            Look::Broken => {
                color = t.link;
                underline = Some(UnderlineStyle {
                    thickness: px(1.),
                    color: Some(t.warn),
                    wavy: true,
                });
            }
            Look::Warn => {
                underline = Some(UnderlineStyle {
                    thickness: px(1.),
                    color: Some(t.warn),
                    wavy: true,
                });
            }
            Look::Id => {
                f.family = t.mono_font.clone();
                color = t.id;
            }
            Look::Code => {
                f.family = t.mono_font.clone();
                background_color = Some(t.bg_chrome);
            }
        }
        if s.highlight {
            background_color = Some(t.bg_selected);
        }
    }
    // Code shows what is written: no ligatures turning `-->` into an arrow.
    if f.family == t.mono_font {
        f.features = FontFeatures::disable_ligatures();
    }
    TextRun {
        len,
        font: f,
        color,
        background_color,
        underline,
        strikethrough: None,
    }
}

/// Text runs covering all of `text`, split where spans and colours start and end. Spans
/// that overlap or fall outside the text are clipped; later spans win, and so do later
/// colours.
pub fn runs(
    text: &str,
    spans: &[Span],
    colors: &[(Range<usize>, Hsla)],
    base: &TextBase,
    t: &Theme,
) -> Vec<TextRun> {
    let mut cuts: Vec<usize> = vec![0, text.len()];
    let ranges = spans
        .iter()
        .map(|s| &s.range)
        .chain(colors.iter().map(|c| &c.0));
    for r in ranges {
        for at in [r.start, r.end] {
            if at <= text.len() && text.is_char_boundary(at) {
                cuts.push(at);
            }
        }
    }
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .filter_map(|w| match *w {
            [a, b] if b > a => {
                let span = spans
                    .iter()
                    .rev()
                    .find(|s| s.range.start <= a && b <= s.range.end);
                let syntax = colors
                    .iter()
                    .rev()
                    .find(|c| c.0.start <= a && b <= c.0.end)
                    .map(|c| c.1);
                Some(run_for(b - a, span, syntax, base, t))
            }
            _ => None,
        })
        .collect()
}

impl RenderOnce for RichText {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx).clone();
        let text_runs = runs(&self.text, &self.spans, &self.colors, &self.base, &t);
        let styled = StyledText::new(self.text.clone()).with_runs(text_runs);
        let links: Vec<(Range<usize>, usize)> = self
            .spans
            .iter()
            .filter_map(|s| Some((s.range.clone(), s.link?)))
            .collect();
        let wrap = div()
            .font_family(self.base.family.clone())
            .text_size(self.base.size)
            .line_height(relative(self.base.line_height))
            .text_color(self.base.color);
        if let Some(sel) = self.select {
            return wrap.child(SelectText {
                id: self.id,
                text: self.text,
                styled,
                sel,
                links,
                on_click: self.on_click,
                on_hover: self.on_hover,
            });
        }
        let mut el = InteractiveText::new(self.id, styled);
        if let Some(f) = self.on_click {
            let ids: Vec<usize> = links.iter().map(|l| l.1).collect();
            el = el.on_click(
                links.iter().map(|l| l.0.clone()).collect(),
                move |i, w, cx| {
                    if let Some(id) = ids.get(i) {
                        f(*id, w, cx)
                    }
                },
            );
        }
        if let Some(f) = self.on_hover {
            el = el.on_hover(move |ix, ev, w, cx| {
                let link = ix.and_then(|ix| links.iter().find(|l| l.0.contains(&ix)).map(|l| l.1));
                f(link, ev.position, w, cx)
            });
        }
        wrap.child(el)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_cover_the_text_and_split_at_spans() {
        let t = Theme::dark(&[]);
        let base = TextBase {
            family: "x".into(),
            size: px(13.),
            color: t.text,
            weight: FontWeight::NORMAL,
            line_height: 1.4,
        };
        let spans = vec![
            Span {
                range: 4..9,
                look: Look::Link,
                link: Some(0),
                ..Default::default()
            },
            Span {
                range: 20..99,
                look: Look::Id,
                ..Default::default()
            },
        ];
        let r = runs("see REF-1 for more", &spans, &[], &base, &t);
        assert_eq!(r.iter().map(|r| r.len).collect::<Vec<_>>(), vec![4, 5, 9]);
        assert_eq!(r.iter().map(|r| r.len).sum::<usize>(), 18);
        assert!(r[1].underline.is_some());
    }

    #[test]
    fn syntax_colours_plain_text_but_not_links() {
        let t = Theme::dark(&[]);
        let base = TextBase {
            family: "x".into(),
            size: px(13.),
            color: t.text,
            weight: FontWeight::NORMAL,
            line_height: 1.4,
        };
        let spans = vec![Span {
            range: 4..9,
            look: Look::Link,
            link: Some(0),
            ..Default::default()
        }];
        let green = gpui_kit::hsla(0.3, 0.5, 0.5, 1.);
        let r = runs("see REF-1 here", &spans, &[(0..14, green)], &base, &t);
        assert_eq!(r.iter().map(|r| r.len).collect::<Vec<_>>(), vec![4, 5, 5]);
        assert_eq!(r[0].color, green);
        assert_eq!(r[1].color, t.link);
        assert_eq!(r[2].color, green);
    }
}
