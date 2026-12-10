//! The Tree view (M5). Filled in at M5.

use gpui_kit::*;

use crate::app::Plumb;

impl Plumb {
    pub fn render_tree(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().p(px(20.)).child("Tree: M5")
    }

    pub fn render_selected_panel(
        &mut self,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
    }
}
