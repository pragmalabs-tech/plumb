//! The hover card: the only element with a shadow. The 300 ms delay is the caller's
//! (`tokens::size::HOVER_DELAY_MS`), so this is just the container.

use gpui_kit::{
    AnyElement, App, BoxShadow, IntoElement, ParentElement, RenderOnce, Styled, Window, div, hsla,
    point, px,
};

use crate::theme::theme;

#[derive(IntoElement, Default)]
pub struct HoverCard {
    children: Vec<AnyElement>,
}

impl HoverCard {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for HoverCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for HoverCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        div()
            .w(px(380.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(6.))
            .bg(t.bg_panel)
            .border_1()
            .border_color(t.border_strong)
            .text_size(px(13.))
            .text_color(t.text)
            .shadow(vec![BoxShadow {
                color: hsla(0., 0., 0., 0.5),
                offset: point(px(0.), px(8.)),
                blur_radius: px(24.),
                spread_radius: px(0.),
                inset: false,
            }])
            .children(self.children)
    }
}
