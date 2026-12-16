//! Text styles used everywhere: captions, mono, IDs, and a plain tooltip.

use gpui_kit::{
    AnyView, App, AppContext as _, Bounds, Context, Div, FontWeight, IntoElement, ParentElement,
    Render, SharedString, Styled, Window, canvas, div, fill, point, px, size,
};

use crate::theme::theme;
use crate::tokens::font;

/// 11 px, weight 600, uppercase, muted: section labels.
pub fn caption(text: impl Into<SharedString>, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .text_size(px(font::CAPTION_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.text_muted)
        .child(SharedString::from(text.into().to_uppercase()))
}

/// Mono, 12 px: paths and code.
pub fn mono(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .font_family(theme(cx).mono_font.clone())
        .text_size(px(font::MONO_SIZE))
        .child(text.into())
}

/// An ID in mono, in the ID colour.
pub fn id_label(text: impl Into<SharedString>, cx: &App) -> Div {
    mono(text, cx).text_color(theme(cx).id)
}

/// An ID that opens what it names: mono, in the link colour, over a dotted line. GPUI can only
/// draw a solid or wavy line under text, so the dots are painted: 1 px each, 1 px apart.
pub fn dotted_link(text: impl Into<SharedString>, cx: &App) -> Div {
    let color = theme(cx).link;
    let dots = canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let mut x = b.left().floor();
            while x < b.right() {
                let dot = Bounds::new(point(x, b.top()), size(px(1.), px(1.)));
                window.paint_quad(fill(dot, color));
                x += px(2.);
            }
        },
    );
    mono(text, cx)
        .relative()
        .line_height(px(20.))
        .text_color(color)
        .cursor_pointer()
        .child(dots.absolute().left_0().right_0().bottom(px(1.)).h(px(1.)))
}

/// A one-line tooltip.
pub struct Tip(pub SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        div()
            .px_2()
            .py_1()
            .bg(t.bg_chrome)
            .border_1()
            .border_color(t.border_strong)
            .rounded(px(4.))
            .text_size(px(12.))
            .text_color(t.text)
            .child(self.0.clone())
    }
}

/// A tooltip builder for `.tooltip(...)`.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}
