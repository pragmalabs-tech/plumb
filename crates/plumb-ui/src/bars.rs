//! The 36 px title bar and the 24 px status bar.

use gpui_kit::{App, Div, Styled, div, px};

use crate::theme::theme;
use crate::tokens::size;

/// A title bar row. Leave 78 px on the left for the macOS traffic lights.
pub fn title_bar(cx: &App) -> Div {
    let t = theme(cx);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .h(px(size::TITLE_BAR))
        .pl(px(78.))
        .pr(px(10.))
        .bg(t.bg_chrome)
        .border_b_1()
        .border_color(t.border)
        .text_size(px(13.))
        .text_color(t.text)
}

/// A status bar row.
pub fn status_bar(cx: &App) -> Div {
    let t = theme(cx);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .h(px(size::STATUS_BAR))
        .px(px(10.))
        .bg(t.bg_chrome)
        .border_t_1()
        .border_color(t.border)
        .text_size(px(12.))
        .text_color(t.text_muted)
}
