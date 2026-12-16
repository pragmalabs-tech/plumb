//! A status pill with round ends, coloured by tone.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window,
    div, px,
};

use crate::theme::{c, theme};
use crate::tokens::{Tone, size};

#[derive(IntoElement)]
pub struct Pill {
    label: SharedString,
    tone: Tone,
    dot: bool,
    strong: bool,
    zoom: f32,
}

impl Pill {
    pub fn new(label: impl Into<SharedString>, tone: Tone) -> Self {
        Pill {
            label: label.into(),
            tone,
            dot: false,
            strong: false,
            zoom: 1.,
        }
    }

    /// Larger or smaller, for a view that zooms.
    pub fn zoom(mut self, zoom: f32) -> Self {
        self.zoom = zoom;
        self
    }

    /// Larger and semibold, as in the factory's screens (`design/factory/`).
    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }

    /// Starts the pill with a dot, as in inlays (`● built`).
    pub fn dot(mut self) -> Self {
        self.dot = true;
        self
    }
}

/// A dot in a tone's colour, and what the colour means.
pub fn legend(label: impl Into<SharedString>, tone: Tone) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(7.))
        .child(div().size(px(12.)).rounded(px(6.)).bg(c(tone.dot())))
        .child(label.into())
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
        let (high, side, text) = if self.strong {
            (19., 8., 12.)
        } else {
            (18., 7., 11.)
        };
        div()
            .flex_none()
            .h(px(high * z))
            .px(px(side * z))
            .flex()
            .items_center()
            .rounded(px(size::PILL_RADIUS * z))
            .bg(bg)
            .text_color(fg)
            .text_size(px(text * z))
            .when(self.strong, |d| {
                d.rounded(px(high / 2. * z))
                    .whitespace_nowrap()
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .child(label)
    }
}
