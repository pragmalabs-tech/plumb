//! The 36 px title bar and the 24 px status bar.

use gpui_kit::{
    App, Div, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div, px,
};

use crate::theme::theme;
use crate::tokens::size;

/// A title bar row. Leave 78 px on the left for the macOS traffic lights.
///
/// A double-click on an empty part does the platform's title bar action: on
/// macOS whatever System Settings says (zoom by default), elsewhere zoom. Wrap
/// each control in [`title_bar_control`] so a double-click on it stays its own.
pub fn title_bar(cx: &App) -> Div {
    let t = theme(cx);
    div()
        .on_mouse_down(MouseButton::Left, |e, window, _| {
            if e.click_count == 2 {
                if cfg!(target_os = "macos") {
                    window.titlebar_double_click();
                } else {
                    window.zoom_window();
                }
            }
        })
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

/// Holds a control in the title bar. A press on it never reaches the bar, so a
/// double-click on a button only does what the button does.
pub fn title_bar_control(child: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(child)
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
