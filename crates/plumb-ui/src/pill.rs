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
    zoom: f32,
}

impl Pill {
    pub fn new(label: impl Into<SharedString>, tone: Tone) -> Self {
        Pill {
            label: label.into(),
            tone,
            dot: false,
            zoom: 1.,
        }
    }

    /// Larger or smaller, for a view that zooms.
    pub fn zoom(mut self, zoom: f32) -> Self {
        self.zoom = zoom;
        self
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
        let z = self.zoom;
        let label = if self.dot {
            format!("● {}", self.label)
        } else {
            self.label.to_string()
        };
        div()
            .flex_none()
            .h(px(18. * z))
            .px(px(7. * z))
            .flex()
            .items_center()
            .rounded(px(size::PILL_RADIUS * z))
            .bg(bg)
            .text_color(fg)
            .text_size(px(11. * z))
            .child(label)
    }
}
