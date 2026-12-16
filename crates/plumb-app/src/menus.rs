//! Right-click menus (MENU-1..4). Each item's result is written in docs/v1-scope.md.
//! The look is `plumb_ui::Menu`; this file says which items each thing gets and runs them.

use gpui_kit::*;
use plumb_core::model::Id;
use plumb_run::crew::Change;
use plumb_ui::MenuItem;

use crate::app::{Goto, Mode, Plumb, View};

#[derive(Debug, Clone, PartialEq)]
pub enum Cmd {
    CloseTab(usize),
    CloseOthers(usize),
    CloseRight(usize),
    Copy(String),
    RevealInPanel(String),
    Open(String),
    OpenInSource(String),
    SendToTerminal(String),
    RevealInFinder(String),
    OpenId(Id),
    ShowInTree(Id),
    /// Changes one thing about the agent with this job.
    SetUp(String, Change),
    /// For the choice that is already made.
    Nothing,
}

pub struct OpenMenu {
    pub pos: Point<Pixels>,
    pub items: Vec<(MenuItem, Cmd)>,
    pub highlight: Option<usize>,
}

/// MENU-1: a tab.
pub fn for_tab(ix: usize, path: &str) -> Vec<(MenuItem, Cmd)> {
    vec![
        (MenuItem::new("Close"), Cmd::CloseTab(ix)),
        (MenuItem::new("Close others"), Cmd::CloseOthers(ix)),
        (MenuItem::new("Close to the right"), Cmd::CloseRight(ix)),
        (
            MenuItem::new("Copy path").separated(),
            Cmd::Copy(path.to_owned()),
        ),
        (
            MenuItem::new("Reveal in project panel"),
            Cmd::RevealInPanel(path.to_owned()),
        ),
    ]
}

/// MENU-2: a file in the project panel.
pub fn for_file(path: &str) -> Vec<(MenuItem, Cmd)> {
    vec![
        (MenuItem::new("Open"), Cmd::Open(path.to_owned())),
        (
            MenuItem::new("Open in Source"),
            Cmd::OpenInSource(path.to_owned()),
        ),
        (
            MenuItem::new("Copy path").separated(),
            Cmd::Copy(path.to_owned()),
        ),
        (
            MenuItem::new("Send to terminal"),
            Cmd::SendToTerminal(path.to_owned()),
        ),
        (
            MenuItem::new("Reveal in Finder"),
            Cmd::RevealInFinder(path.to_owned()),
        ),
    ]
}

/// MENU-3: a tree node or a link to one, the same items as its hover card plus Copy ID.
/// `place` is `path:line`.
pub fn for_node(id: &Id, place: &str) -> Vec<(MenuItem, Cmd)> {
    vec![
        (MenuItem::new("Open"), Cmd::OpenId(id.clone())),
        (MenuItem::new("Show in tree"), Cmd::ShowInTree(id.clone())),
        (
            MenuItem::new("Copy ID").separated(),
            Cmd::Copy(id.to_string()),
        ),
        (
            MenuItem::new("Send to terminal"),
            Cmd::SendToTerminal(place.to_owned()),
        ),
    ]
}

impl Plumb {
    pub fn show_menu(
        &mut self,
        pos: Point<Pixels>,
        items: Vec<(MenuItem, Cmd)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hover = Default::default();
        self.menu = Some(OpenMenu {
            pos,
            items,
            highlight: None,
        });
        window.focus(&self.menu_focus, cx);
        cx.notify();
    }

    pub fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    fn pick(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let cmd = self
            .menu
            .as_ref()
            .and_then(|m| m.items.get(ix))
            .map(|(_, c)| c.clone());
        self.close_menu(window, cx);
        if let Some(cmd) = cmd {
            self.run(cmd, window, cx);
        }
    }

    pub fn run(&mut self, cmd: Cmd, window: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            Cmd::CloseTab(ix) => self.close_tab(ix, cx),
            Cmd::CloseOthers(ix) => {
                for i in (0..self.tabs.len()).rev().filter(|&i| i != ix) {
                    self.close_tab(i, cx);
                }
            }
            Cmd::CloseRight(ix) => {
                for i in (ix + 1..self.tabs.len()).rev() {
                    self.close_tab(i, cx);
                }
            }
            Cmd::Copy(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            Cmd::RevealInPanel(path) => {
                if let Some(p) = self.project(cx) {
                    let root = p.ws.config().root.clone();
                    for dir in crate::panel::ancestors(&path, &root) {
                        self.folded.remove(&dir);
                    }
                }
                self.panel_sel = Some(path);
                window.focus(&self.panel_focus, cx);
            }
            Cmd::Open(path) => self.open(&path, Goto::Top, window, cx),
            Cmd::OpenInSource(path) => {
                // open_tab, not open: an HTML file opens here in Source, not in the browser.
                self.open_tab(&path, Goto::Top, window, cx);
                let rendered = self
                    .tabs
                    .get(self.active)
                    .is_some_and(|t| t.path == path && t.mode == Mode::Rendered);
                if rendered {
                    self.toggle_source(window, cx);
                }
            }
            Cmd::SendToTerminal(text) => self.type_in_terminal(&text, window, cx),
            Cmd::RevealInFinder(path) => {
                if let Some(p) = &self.project {
                    let abs = p.read(cx).abs(&path);
                    cx.reveal_path(&abs);
                }
            }
            Cmd::OpenId(id) => {
                let file = self
                    .project(cx)
                    .and_then(|p| p.ws.graph().node(&id))
                    .map(|n| n.file.to_string());
                if let Some(file) = file {
                    self.set_view(View::Read, cx);
                    self.open(&file, Goto::Id(id), window, cx);
                }
            }
            Cmd::Nothing => {}
            Cmd::SetUp(job, change) => self.set_up_agent(&job, change, cx),
            Cmd::ShowInTree(id) => {
                self.selected_node = Some(id);
                self.tree_reveal = true;
                self.set_view(View::Tree, cx);
            }
        }
        cx.notify();
    }

    /// The open menu, drawn above everything, placed at the click and kept on screen.
    pub fn render_menu(&mut self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let m = self.menu.as_ref()?;
        let items: Vec<MenuItem> = m.items.iter().map(|(i, _)| i.clone()).collect();
        let pick = cx.entity().downgrade();
        let over = cx.entity().downgrade();
        Some(
            deferred(
                anchored()
                    .position(m.pos)
                    .snap_to_window_with_margin(px(8.))
                    .child(
                        div()
                            .id("menu-layer")
                            .occlude()
                            .track_focus(&self.menu_focus)
                            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, w, cx| {
                                cx.stop_propagation();
                                let Some(m) = this.menu.as_mut() else { return };
                                let len = m.items.len();
                                match ev.keystroke.key.as_str() {
                                    "down" | "up" => {
                                        m.highlight = plumb_ui::menu::step(
                                            m.highlight,
                                            len,
                                            ev.keystroke.key == "down",
                                        );
                                        cx.notify();
                                    }
                                    "enter" => {
                                        if let Some(i) = m.highlight {
                                            this.pick(i, w, cx);
                                        }
                                    }
                                    "escape" => this.close_menu(w, cx),
                                    _ => {}
                                }
                            }))
                            .on_mouse_down_out(cx.listener(|this, _, w, cx| this.close_menu(w, cx)))
                            .child(
                                plumb_ui::Menu::new("menu", items)
                                    .highlight(m.highlight)
                                    .on_pick(move |i, w, cx| {
                                        let _ = pick.update(cx, |this, cx| this.pick(i, w, cx));
                                    })
                                    .on_highlight(move |i, _, cx| {
                                        let _ = over.update(cx, |this, cx| {
                                            if let Some(m) = this.menu.as_mut() {
                                                m.highlight = Some(i);
                                                cx.notify();
                                            }
                                        });
                                    }),
                            ),
                    ),
            )
            .with_priority(3),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Cmd, Id, MenuItem, for_file, for_node, for_tab};

    #[test]
    fn each_target_gets_the_items_the_scope_doc_lists() {
        let labels = |v: Vec<(MenuItem, Cmd)>| -> Vec<String> {
            v.into_iter().map(|(i, _)| i.label.to_string()).collect()
        };
        assert_eq!(
            labels(for_tab(1, "intent/x.md")),
            [
                "Close",
                "Close others",
                "Close to the right",
                "Copy path",
                "Reveal in project panel"
            ]
        );
        assert_eq!(
            labels(for_file("intent/x.md")),
            [
                "Open",
                "Open in Source",
                "Copy path",
                "Send to terminal",
                "Reveal in Finder"
            ]
        );
        let id: Id = "CHECKOUT-5".into();
        let node = for_node(&id, "intent/features/checkout.md:25");
        assert_eq!(node[2].1, Cmd::Copy("CHECKOUT-5".into()));
        assert_eq!(
            labels(node),
            ["Open", "Show in tree", "Copy ID", "Send to terminal"]
        );
    }
}
