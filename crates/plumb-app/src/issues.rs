//! The Issues view and Fix with Claude (M6). Filled in at M6.

use gpui_kit::*;

use crate::app::Plumb;
use crate::project::Project;

pub struct FixDraft;

impl FixDraft {
    pub fn refresh(&mut self, _: &Project) {}
}

impl Plumb {
    pub fn render_issues(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().p(px(20.)).child("Issues: M6")
    }

    pub fn render_fix_panel(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }

    pub fn select_issue(&mut self, ix: usize, _: &mut Window, cx: &mut Context<Self>) {
        self.selected_issue = Some(ix);
        cx.notify();
    }
}
