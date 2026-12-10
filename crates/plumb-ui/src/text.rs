//! Text styles used everywhere: captions, mono, IDs, and a plain tooltip.

use gpui_kit::{
    AnyView, App, AppContext as _, Context, Div, FontWeight, IntoElement, ParentElement, Render,
    SharedString, Styled, Window, div, px,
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
