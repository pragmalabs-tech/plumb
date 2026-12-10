//! A status pill: 9 px radius, coloured by tone.

use gpui_kit::{
    App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px,
};

use crate::theme::theme;
use crate::tokens::{Tone, size};

#[derive(IntoElement)]
pub struct Pill {
    label: SharedString,
    tone: Tone,
    dot: bool,
}

impl Pill {
    pub fn new(label: impl Into<SharedString>, tone: Tone) -> Self {
        Pill {
            label: label.into(),
            tone,
            dot: false,
        }
    }

    /// Starts the pill with a dot, as in inlays (`● built`).
    pub fn dot(mut self) -> Self {
        self.dot = true;
        self
    }
}

impl RenderOnce for Pill {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (bg, fg) = theme(cx).tone(self.tone);
        let label = if self.dot {
            format!("● {}", self.label)
        } else {
            self.label.to_string()
        };
        div()
            .flex_none()
            .h(px(18.))
            .px(px(7.))
            .flex()
            .items_center()
            .rounded(px(size::PILL_RADIUS))
            .bg(bg)
            .text_color(fg)
            .text_size(px(11.))
            .child(label)
    }
}
