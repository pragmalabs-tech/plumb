//! Terminal tabs in the dock (M4). Filled in at M4.

use std::path::PathBuf;

use gpui_kit::*;

use crate::app::Plumb;

#[derive(Default)]
pub struct Terminals {
    root: Option<PathBuf>,
}

impl Terminals {
    pub fn set_root(&mut self, root: PathBuf) {
        self.root = Some(root);
    }
    pub fn ensure(&mut self, _: &mut Window, _: &mut App) {}
    pub fn add(&mut self, _: &mut Window, _: &mut App) {}
    pub fn focus(&mut self, _: &mut Window, _: &mut App) {}
    pub fn is_focused(&self, _: &Window, _: &App) -> bool {
        false
    }
    pub fn type_text(&mut self, _: &str, _: &mut App) {}
}

impl Plumb {
    pub fn render_terminals(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().p(px(12.)).child("Terminal: M4")
    }
}
