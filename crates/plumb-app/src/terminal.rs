//! Terminal tabs in the dock (M4): the person's own shell in the repo root. The app's only
//! hooks are `@ID` expansion (an [`InputFilter`]) and links in output (a [`LinkDetector`]).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use plumb_term::{
    Found, InputFilter, LinkDetector, Terminal, TerminalEvent, TerminalOptions, TerminalStyle,
};
use plumb_ui::{Button, theme};

use crate::app::{DockTab, Goto, Plumb};

/// What the terminal knows about the intent: ID → `path:line`. Rebuilt on every parse.
#[derive(Default)]
pub struct Index {
    ids: HashMap<String, (String, u32)>,
    root: PathBuf,
}

type Shared = Rc<RefCell<Index>>;

struct Expand(Shared);

impl InputFilter for Expand {
    fn on_word(&self, word: &str, _: char) -> Option<String> {
        let id = word.strip_prefix('@')?;
        let index = self.0.borrow();
        let (path, line) = index.ids.get(id)?;
        Some(format!("@{path}:{line}"))
    }
}

struct Links(Shared);

impl LinkDetector for Links {
    fn find(&self, line: &str) -> Vec<Found> {
        let index = self.0.borrow();
        let mut out = Vec::new();
        let mut start = None;
        let is_word = |c: char| !c.is_whitespace() && !"()[]<>\"'`,;|".contains(c);
        for (i, c) in line
            .char_indices()
            .chain(std::iter::once((line.len(), ' ')))
        {
            match (start, is_word(c)) {
                (None, true) => start = Some(i),
                (Some(s), false) => {
                    if let Some(found) = link_in(&index, line, s, i) {
                        out.push(found);
                    }
                    start = None;
                }
                _ => {}
            }
        }
        out
    }
}

/// A token is a link when it is a known ID, or `path:line` for a file in the repo.
fn link_in(index: &Index, line: &str, start: usize, end: usize) -> Option<Found> {
    let raw = line.get(start..end)?;
    let lead = raw.len() - raw.trim_start_matches(['@', '#']).len();
    let token = raw
        .trim_start_matches(['@', '#'])
        .trim_end_matches(['.', ':', ')', ',']);
    let range = start + lead..start + lead + token.len();
    if index.ids.contains_key(token) {
        return Some(Found {
            range,
            target: format!("id:{token}"),
        });
    }
    let (path, rest) = token.split_once(':')?;
    let line_no: u32 = rest.split(':').next()?.parse().ok()?;
    let path = path.strip_prefix("./").unwrap_or(path);
    index.root.join(path).is_file().then(|| Found {
        range,
        target: format!("file:{line_no}:{path}"),
    })
}

pub struct Terminals {
    tabs: Vec<Entity<Terminal>>,
    active: usize,
    index: Shared,
    next: usize,
    names: Vec<String>,
    _subs: Vec<Subscription>,
}

impl Default for Terminals {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active: 0,
            index: Rc::new(RefCell::new(Index::default())),
            next: 1,
            names: Vec::new(),
            _subs: Vec::new(),
        }
    }
}

pub fn style(cx: &App) -> TerminalStyle {
    let t = theme(cx);
    let h = |c: u32| -> Hsla { rgb(c).into() };
    TerminalStyle {
        font_family: t.mono_font.clone(),
        font_size: px(12.),
        line_height: 1.45,
        foreground: h(0xC5C9D0),
        background: h(0x141518),
        cursor: h(0xC5C9D0),
        selection: h(0x8AB4F8).opacity(0.28),
        link: t.link,
        ansi: [
            h(0x2E3138),
            h(0xE06C75),
            h(0x9FD3A8),
            h(0xE5C07B),
            h(0x8AB4F8),
            h(0xD6C8F7),
            h(0x7FCFCF),
            h(0xC5C9D0),
            h(0x6B7280),
            h(0xF28B82),
            h(0xB5E3BC),
            h(0xF2D399),
            h(0xA8C7FA),
            h(0xE4DAFB),
            h(0xA3E0E0),
            h(0xFFFFFF),
        ],
    }
}

impl Terminals {
    pub fn set_root(&mut self, root: PathBuf) {
        self.index.borrow_mut().root = root;
    }

    /// Refreshes the IDs `@ID` and links know about.
    pub fn set_ids(&mut self, ids: HashMap<String, (String, u32)>) {
        self.index.borrow_mut().ids = ids;
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn active(&self) -> Option<&Entity<Terminal>> {
        self.tabs.get(self.active)
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.active()
            .is_some_and(|t| t.focus_handle(cx).contains_focused(window, cx))
    }

    pub fn focus(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(t) = self.active() {
            let f = t.focus_handle(cx);
            window.focus(&f, cx);
        }
    }

    /// Types text at the prompt, as a paste, never pressing Enter.
    pub fn type_text(&mut self, text: &str, cx: &mut App) {
        if let Some(t) = self.active().cloned() {
            t.update(cx, |t, _| t.paste(text));
        }
    }
}

impl Plumb {
    /// Gives the terminals the IDs of the current graph (for `@ID` and links).
    pub fn sync_terminal_ids(&mut self, cx: &App) {
        let Some(p) = self.project(cx) else { return };
        let ids =
            p.ws.graph()
                .nodes
                .iter()
                .map(|n| {
                    (
                        n.id.to_string(),
                        (n.file.to_string(), n.span.map_or(1, |s| s.line)),
                    )
                })
                .collect();
        self.terminals.set_ids(ids);
    }

    /// The first terminal, if none is open yet.
    pub fn ensure_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminals.is_empty() {
            self.add_terminal(None, window, cx);
        }
    }

    /// A new terminal tab running `$SHELL -l`, or `program` when given (Fix with Claude).
    pub fn add_terminal(
        &mut self,
        program: Option<(String, Vec<String>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<Terminal>> {
        let root = self.project(cx)?.root.clone();
        let name = program.as_ref().map_or_else(
            || {
                let sh = std::env::var("SHELL").unwrap_or_default();
                sh.rsplit('/').next().unwrap_or("shell").to_owned()
            },
            |(p, _)| p.rsplit('/').next().unwrap_or(p).to_owned(),
        );
        // A test ends while a shell still prints, and gpui's test scheduler then ends the whole
        // program. This prints nothing.
        #[cfg(test)]
        let program = program.or_else(|| Some(("/bin/cat".to_owned(), vec![])));
        let opts = TerminalOptions {
            cwd: root,
            program,
            env: HashMap::new(),
        };
        let index = self.terminals.index.clone();
        let term = match Terminal::spawn(opts, style(cx), cx) {
            Ok(t) => t,
            Err(e) => {
                self.notice = Some(format!("Couldn't start a shell: {e}"));
                cx.notify();
                return None;
            }
        };
        term.update(cx, |t, _| {
            t.set_hooks(Rc::new(Expand(index.clone())), Rc::new(Links(index)));
        });
        let sub = cx.subscribe_in(
            &term,
            window,
            |this, term, ev: &TerminalEvent, window, cx| match ev {
                TerminalEvent::OpenLink(target) => this.open_terminal_link(target, window, cx),
                TerminalEvent::Exited(_) => this.terminal_exited(term, window, cx),
                TerminalEvent::Title(_) => cx.notify(),
            },
        );
        self.terminals._subs.push(sub);
        let n = self.terminals.next;
        self.terminals.next += 1;
        self.terminals
            .names
            .push(if n == 1 { name } else { format!("{name} {n}") });
        self.terminals.tabs.push(term.clone());
        self.terminals.active = self.terminals.tabs.len() - 1;
        self.dock_tab = DockTab::Terminal;
        self.terminal_shows = true;
        self.terminals.focus(window, cx);
        cx.notify();
        Some(term)
    }

    fn open_terminal_link(&mut self, target: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = target.strip_prefix("id:") {
            let found = self.project(cx).and_then(|p| {
                p.ws.graph()
                    .nodes
                    .iter()
                    .find(|n| n.id.to_string() == id)
                    .map(|n| (n.file.to_string(), n.id.clone()))
            });
            if let Some((file, id)) = found {
                self.open(&file, Goto::Id(id), window, cx);
            }
        } else if let Some(rest) = target.strip_prefix("file:")
            && let Some((line, path)) = rest.split_once(':')
        {
            let line = line.parse().unwrap_or(1);
            self.open(path, Goto::Line(line), window, cx);
        }
    }

    /// A shell ended: its tab stays, marked "ended", so the output can still be read.
    /// A program run for Fix with Claude ending means Claude stopped: re-read the intent.
    fn terminal_exited(&mut self, _: &Entity<Terminal>, _: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
    }

    fn close_terminal(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.terminals.tabs.len() {
            return;
        }
        self.terminals.tabs.remove(ix);
        self.terminals.names.remove(ix);
        if self.terminals.active >= self.terminals.tabs.len() {
            self.terminals.active = self.terminals.tabs.len().saturating_sub(1);
        }
        if self.terminals.is_empty() {
            self.close_dock_tab(DockTab::Terminal, cx);
        } else {
            self.terminals.focus(window, cx);
        }
        cx.notify();
    }

    pub fn render_terminals(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = theme(cx).clone();
        if self.terminals.is_empty() {
            self.ensure_terminal(window, cx);
        }
        let context = self.context(cx);
        let this = cx.entity().downgrade();
        let mut tabs = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .min_w_0()
            .overflow_hidden();
        for (i, name) in self.terminals.names.iter().enumerate() {
            let active = i == self.terminals.active;
            let exited = self
                .terminals
                .tabs
                .get(i)
                .and_then(|e| e.read(cx).exited())
                .is_some();
            let label = if exited {
                format!("{name} · ended")
            } else {
                name.clone()
            };
            let w1 = this.clone();
            let w2 = this.clone();
            tabs = tabs.child(
                div()
                    .id(("term-tab", i))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(px(4.))
                    .text_size(px(12.))
                    .when(active, |d| d.bg(t.border).text_color(t.text))
                    .when(!active, |d| {
                        d.text_color(t.text_muted).hover(|d| d.bg(t.bg_hover_row))
                    })
                    .cursor_pointer()
                    .on_click(move |_, w, cx| {
                        let _ = w1.update(cx, |this, cx| {
                            this.terminals.active = i;
                            this.terminals.focus(w, cx);
                            cx.notify();
                        });
                    })
                    .child(label)
                    .when(self.terminals.names.len() > 1, |d| {
                        d.child(
                            div()
                                .id(("term-close", i))
                                .text_color(t.text_faint)
                                .hover(|d| d.text_color(t.text))
                                .on_click(move |_, w, cx| {
                                    cx.stop_propagation();
                                    let _ = w2.update(cx, |this, cx| this.close_terminal(i, w, cx));
                                })
                                .child("×"),
                        )
                    }),
            );
        }
        let add = this.clone();
        tabs = tabs.child(
            div()
                .id("term-add")
                .px(px(6.))
                .text_color(t.text_faint)
                .hover(|d| d.text_color(t.text))
                .cursor_pointer()
                .on_click(move |_, w, cx| {
                    let _ = add.update(cx, |this, cx| {
                        this.add_terminal(None, w, cx);
                    });
                })
                .child("+"),
        );
        let insert = this.clone();
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h(px(32.))
            .px(px(10.))
            .border_b_1()
            .border_color(t.border)
            .child(tabs)
            .child(div().flex_1())
            .when_some(context, |d, (label, place)| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .text_color(t.text_muted)
                        .child("context"),
                )
                .child(
                    div()
                        .id("term-context")
                        .px(px(8.))
                        .py(px(1.))
                        .rounded(px(9.))
                        .bg(t.border)
                        .text_color(t.id)
                        .font_family(t.mono_font.clone())
                        .text_size(px(12.))
                        .child(label)
                        .tooltip(plumb_ui::tip(place)),
                )
                .child(Button::new("term-insert", "Insert").keys("⌘⇧I").on_click(
                    move |_, w, cx| {
                        let _ = insert.update(cx, |this, cx| {
                            if let Some((_, place)) = this.context(cx) {
                                this.type_in_terminal(&place, w, cx);
                            }
                        });
                    },
                ))
            });
        let body = self.terminals.active().cloned();
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(0x141518))
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .when_some(body, |d, term| d.child(term)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Expand, Index, InputFilter, LinkDetector, Links, Shared};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::rc::Rc;

    fn index() -> Shared {
        let mut ids = HashMap::new();
        ids.insert(
            "CHECKOUT-5".to_owned(),
            ("intent/features/checkout.md".to_owned(), 25),
        );
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront");
        Rc::new(RefCell::new(Index { ids, root }))
    }

    #[test]
    fn at_id_expands_only_known_ids() {
        let e = Expand(index());
        assert_eq!(
            e.on_word("@CHECKOUT-5", ' ').as_deref(),
            Some("@intent/features/checkout.md:25")
        );
        assert_eq!(e.on_word("CHECKOUT-5", ' '), None);
        assert_eq!(e.on_word("@NOPE-1", '\r'), None);
    }

    #[test]
    fn links_in_output() {
        let l = Links(index());
        let line = "a1f3c2e Swap coupon (Spec: CHECKOUT-5) see intent/features/checkout.md:27 and nope.md:3";
        let found = l.find(line);
        let targets: Vec<_> = found.iter().map(|f| f.target.as_str()).collect();
        assert_eq!(
            targets,
            ["id:CHECKOUT-5", "file:27:intent/features/checkout.md"]
        );
        assert_eq!(&line[found[0].range.clone()], "CHECKOUT-5");
    }
}
