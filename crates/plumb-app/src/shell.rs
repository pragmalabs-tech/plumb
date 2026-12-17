//! The frame every view shares: project panel, tabs, dock and status bar
//! (v1-scope "Layout").

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use plumb_ui::tokens::size as sz;
use plumb_ui::{Button, Segment, Segmented, TabItem, TabStrip, caption, mono, status_bar, theme};

use crate::app::{DockTab, Goto, Mode, Plumb, View};

fn ago(d: std::time::Duration) -> String {
    match d.as_secs() {
        0..=4 => "just now".into(),
        s @ 5..=59 => format!("{s} s ago"),
        s @ 60..=3599 => format!("{} min ago", s / 60),
        s => format!("{} h ago", s / 3600),
    }
}

impl Plumb {
    pub fn render_project_panel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx).clone();
        let Some(p) = self.project(cx) else {
            return div().into_any_element();
        };
        let root = p.ws.config().root.clone();
        let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for i in p.ws.graph().issues.iter().filter(|i| !i.ignored) {
            *counts.entry(&i.file).or_default() += 1;
        }
        let active = self
            .tabs
            .get(self.active)
            .map(|t| t.path.clone())
            .filter(|_| self.view == View::Read);
        let mut rows: Vec<AnyElement> = vec![];
        let (entries, docs_start) =
            crate::panel::with_docs(&p.files, &root, &p.doc_files, &self.folded);
        let focused = self.panel_focus.is_focused(window);
        let keyed = |id: &str| focused && self.panel_sel.as_deref() == Some(id);
        for (n, e) in entries.iter().cloned().enumerate() {
            if n == docs_start {
                // DOCS-1: the docs folders, below the intent, read-only.
                rows.push(
                    div()
                        .mt(px(12.))
                        .mb(px(2.))
                        .px(px(10.))
                        .child(caption("Docs", cx))
                        .into_any_element(),
                );
            }
            let (path, name, depth) = match e {
                crate::panel::Entry::Dir {
                    key,
                    name,
                    depth,
                    folded,
                } => {
                    // SHELL-9: a click folds or unfolds the folder.
                    let sel = keyed(&key);
                    rows.push(
                        plumb_ui::Row::new(SharedString::from(format!("dir-{key}")))
                            .depth(depth)
                            .selected(sel)
                            .child(div().w(px(10.)).text_color(t.text_faint).child(if folded {
                                "▸"
                            } else {
                                "▾"
                            }))
                            .child(div().text_color(t.text_muted).child(format!("{name}/")))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                if !this.folded.remove(&key) {
                                    this.folded.insert(key.clone());
                                }
                                this.panel_sel = Some(key.clone());
                                w.focus(&this.panel_focus, cx);
                                cx.notify();
                            }))
                            .into_any_element(),
                    );
                    continue;
                }
                crate::panel::Entry::File { path, name, depth } => (path, name, depth),
            };
            let rel = path.strip_prefix(&format!("{root}/")).unwrap_or(&path);
            let count = counts.get(path.as_str()).copied().unwrap_or(0);
            let ledger = rel == "_foundation/status.md";
            let open_path = path.clone();
            let filter_path = path.clone();
            let badge = if count > 0 {
                Some(
                    div()
                        .id(("badge", n))
                        .px(px(5.))
                        .rounded(px(3.))
                        .text_size(px(11.))
                        .text_color(t.warn)
                        .hover(|s| s.bg(theme_hover()))
                        .child(format!("⚠ {count}"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.show_issues(Some(filter_path.clone()), cx);
                        }))
                        .into_any_element(),
                )
            } else if ledger {
                Some(
                    div()
                        .text_size(px(11.))
                        .text_color(t.text_faint)
                        .child("ledger")
                        .into_any_element(),
                )
            } else {
                None
            };
            let mut row = plumb_ui::Row::new(("file", n))
                .depth(depth)
                .selected(keyed(&path) || (!focused && active.as_deref() == Some(path.as_str())))
                .child(div().w(px(10.)))
                .child(
                    div()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(name),
                )
                .on_click(cx.listener(move |this, _, w, cx| {
                    this.panel_sel = Some(open_path.clone());
                    this.open(&open_path, Goto::Top, w, cx);
                }))
                .on_right_click({
                    let me = cx.entity().downgrade();
                    let path = path.clone();
                    move |pos, w, cx| {
                        let _ = me.update(cx, |this, cx| {
                            this.panel_sel = Some(path.clone());
                            this.show_menu(pos, crate::menus::for_file(&path), w, cx);
                        });
                    }
                });
            if let Some(b) = badge {
                row = row.badge(b);
            }
            rows.push(row.into_any_element());
        }
        div()
            .id("project-panel")
            .track_focus(&self.panel_focus)
            .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, w, cx| {
                use crate::panel::Action;
                let k = &ev.keystroke;
                if k.modifiers.modified() {
                    return;
                }
                let action = crate::panel::key(&entries, this.panel_sel.as_deref(), &k.key);
                if action == Action::None {
                    return;
                }
                cx.stop_propagation();
                match action {
                    Action::Select(id) => this.panel_sel = Some(id),
                    Action::Fold(key) => {
                        this.folded.insert(key);
                    }
                    Action::Unfold(key) => {
                        this.folded.remove(&key);
                    }
                    Action::Open(path) => {
                        this.open(&path, Goto::Top, w, cx);
                        // Keep the keyboard in the panel, as Zed does.
                        w.focus(&this.panel_focus, cx);
                    }
                    Action::None => {}
                }
                cx.notify();
            }))
            .flex()
            .flex_col()
            .flex_none()
            .w(px(sz::PROJECT_PANEL))
            .h_full()
            .bg(t.bg_panel)
            .border_r_1()
            .border_color(t.border)
            .child(
                div()
                    .h(px(sz::TAB_STRIP))
                    .flex()
                    .flex_none()
                    .items_center()
                    .px(px(10.))
                    .border_b_1()
                    .border_color(t.border)
                    .child(caption("Project", cx)),
            )
            .child(
                div()
                    .id("project-rows")
                    .flex_1()
                    .overflow_y_scroll()
                    .py(px(4.))
                    .child(
                        plumb_ui::Row::new("root")
                            .child(div().text_color(t.text_faint).child("▾"))
                            .child(div().text_color(t.text_muted).child(format!("{root}/"))),
                    )
                    .children(rows),
            )
            .into_any_element()
    }

    pub fn render_main(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx).clone();
        let inner = match self.view {
            View::Read => self.render_read_area(window, cx).into_any_element(),
            View::Project => self.render_project(window, cx),
            View::Board => self.render_board(window, cx),
            View::Agents => self.render_agents(cx),
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(t.bg_editor)
            .child(inner)
    }

    fn render_read_area(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = theme(cx).clone();
        if self.tabs.is_empty() {
            return div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .text_color(t.text_muted)
                .child("Open a file from the project panel.")
                .child(mono("⌘P  find a file or an ID", cx).text_color(t.text_faint));
        }
        let tabs: Vec<TabItem> = self
            .tabs
            .iter()
            .map(|tab| {
                let name = tab.path.rsplit('/').next().unwrap_or(&tab.path).to_owned();
                let dirty = tab.source.as_ref().is_some_and(|s| s.read(cx).dirty);
                TabItem::new(name).closable().dirty(dirty)
            })
            .collect();
        let this = cx.entity().downgrade();
        let this2 = this.clone();
        let this3 = this.clone();
        let ix = self.active;
        let (path, mode) = match self.tabs.get(ix) {
            Some(tab) => (tab.path.clone(), tab.mode),
            None => (String::new(), Mode::Rendered),
        };
        let page = self.previewable(&path, cx);
        let is_md = path.ends_with(".md") || page;
        let content = match mode {
            Mode::Rendered if page => self.render_preview(ix, window, cx),
            Mode::Rendered => self.render_read(ix, window, cx).into_any_element(),
            Mode::Source => self.render_source(ix, window, cx).into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                TabStrip::new("main-tabs", tabs, Some(ix))
                    .on_select(move |i, _, cx| {
                        let _ = this.update(cx, |this, cx| {
                            this.active = i;
                            this.hover = Default::default();
                            cx.notify();
                        });
                    })
                    .on_close(move |i, _, cx| {
                        let _ = this2.update(cx, |this, cx| this.close_tab(i, cx));
                    })
                    .on_right_click({
                        let me = cx.entity().downgrade();
                        move |i, pos, w, cx| {
                            let _ = me.update(cx, |this, cx| {
                                let Some(path) = this.tabs.get(i).map(|t| t.path.clone()) else {
                                    return;
                                };
                                this.show_menu(pos, crate::menus::for_tab(i, &path), w, cx);
                            });
                        }
                    }),
            )
            .child(
                div()
                    .h(px(32.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .px(px(14.))
                    .border_b_1()
                    .border_color(t.border)
                    .child(mono(path.replace('/', " › "), cx).text_color(t.text_muted))
                    .child(div().flex_1())
                    .when(is_md, |d| {
                        d.child(
                            Segmented::new(
                                "mode",
                                vec![Segment::new("Rendered"), Segment::new("Source")],
                                usize::from(mode == Mode::Source),
                            )
                            .on_select(move |i, w, cx| {
                                let want = if i == 0 { Mode::Rendered } else { Mode::Source };
                                let _ = this3.update(cx, |this, cx| {
                                    if this.tabs.get(this.active).is_some_and(|t| t.mode != want) {
                                        this.toggle_source(w, cx);
                                    }
                                });
                            }),
                        )
                        .child(mono("⌘/", cx).text_color(t.text_faint))
                    }),
            )
            .child(div().flex().flex_col().flex_1().min_h_0().child(content))
    }

    pub fn render_dock(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx).clone();
        let mode = self.tabs.get(self.active).map(|t| t.mode);
        let panel = match mode {
            _ if !self.view.has_panel() => None,
            Some(Mode::Source) => Some(("Intent", DockTab::Panel)),
            _ => Some(("Links", DockTab::Panel)),
        };
        let issues = self.issues_show.then_some(("Issues", DockTab::Issues));
        let terminal = self
            .terminal_shows
            .then_some(("Terminal", DockTab::Terminal));
        let tabs: Vec<(&str, DockTab)> = panel.into_iter().chain(issues).chain(terminal).collect();
        let active = tabs.iter().position(|(_, tab)| *tab == self.dock_tab);
        let items = tabs.iter().map(|(name, tab)| {
            let item = TabItem::new(*name);
            if *tab == DockTab::Panel {
                item
            } else {
                item.closable()
            }
        });
        let items = items.collect();
        let tabs: std::rc::Rc<[DockTab]> = tabs.iter().map(|(_, tab)| *tab).collect();
        let (this, closes, on_close) = (cx.entity().downgrade(), tabs.clone(), cx.entity());
        let body = match self.dock_tab {
            DockTab::Panel if mode == Some(Mode::Source) => {
                self.render_intent_panel(window, cx).into_any_element()
            }
            DockTab::Panel => self.render_links_panel(window, cx).into_any_element(),
            DockTab::Issues if self.fix.is_some() => self.render_fix_panel(window, cx),
            DockTab::Issues => self.render_issues(cx),
            DockTab::Terminal => self.render_terminals(window, cx).into_any_element(),
        };
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(self.dock_w(window)))
            .h_full()
            .bg(t.bg_panel)
            .border_l_1()
            .border_color(t.border)
            .child(
                div()
                    .id("dock-resize")
                    .absolute()
                    .left(px(-3.))
                    .top_0()
                    .w(px(6.))
                    .h_full()
                    .cursor_col_resize()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.resizing_dock = true;
                            cx.notify();
                        }),
                    ),
            )
            .child(
                TabStrip::new("dock-tabs", items, active)
                    .on_select(move |i, w, cx| {
                        let Some(tab) = tabs.get(i).copied() else {
                            return;
                        };
                        let _ = this.update(cx, |this, cx| {
                            this.dock_tab = tab;
                            if tab == DockTab::Terminal {
                                this.ensure_terminal(w, cx);
                            }
                            cx.notify();
                        });
                    })
                    .on_close(move |i, _, cx| {
                        if let Some(tab) = closes.get(i).copied() {
                            on_close.update(cx, |this, cx| this.close_dock_tab(tab, cx));
                        }
                    }),
            )
            .child(div().flex().flex_col().flex_1().min_h_0().child(body))
    }

    /// Whether the dock is on screen. Project, Board and Agents have no panel of their own, and
    /// need the room, so there only the list of issues or the terminal opens it.
    pub fn dock_shows(&self) -> bool {
        self.view.has_panel() || self.dock_tab != DockTab::Panel
    }

    /// Closes the list of issues or the terminal. The terminal's shells run on.
    pub fn close_dock_tab(&mut self, tab: DockTab, cx: &mut Context<Self>) {
        match tab {
            DockTab::Panel => return,
            DockTab::Issues => {
                (self.issues_show, self.fix, self.selected_issue) = (false, None, None)
            }
            DockTab::Terminal => self.terminal_shows = false,
        }
        if self.dock_tab == tab {
            self.dock_tab = if self.issues_show {
                DockTab::Issues
            } else if self.terminal_shows {
                DockTab::Terminal
            } else {
                DockTab::Panel
            };
        }
        cx.notify();
    }

    /// The dock's width now: what the person dragged to, kept within half the window as it
    /// shrinks (SHELL-10).
    pub fn dock_w(&self, window: &Window) -> f32 {
        plumb_ui::tokens::size::dock_width(self.dock_width, f32::from(window.viewport_size().width))
    }

    pub fn render_status_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx).clone();
        let Some(p) = self.project(cx) else {
            return status_bar(cx).child("No repo open · ⌘O");
        };
        let g = p.ws.graph();
        let shown = g.issues.iter().filter(|i| !i.ignored).count();
        let ignored = g.issues.len() - shown;
        let errors = g
            .issues
            .iter()
            .filter(|i| !i.ignored && i.severity == plumb_core::Severity::Error)
            .count();
        let summary = crate::present::summary(g);
        // Screenshots made for the README (BRAND-3) must not change from run to run.
        let still = cfg!(feature = "shot") && std::env::var_os("PLUMB_STILL").is_some();
        let when = if still {
            "parsed just now".to_owned()
        } else {
            format!(
                "parsed {} · {:.1} ms",
                ago(p.parsed_at.elapsed()),
                p.parse_time.as_secs_f64() * 1000.
            )
        };
        let notice = self.notice.clone();
        let branch = p.branch.clone();
        status_bar(cx)
            .children(branch.map(|b| mono(format!("⎇ {b}"), cx).text_color(t.text_muted)))
            .child(
                div()
                    .id("status-issues")
                    .debug_selector(|| "status-issues".into())
                    .relative()
                    .children(crate::spot::spot(|| "status-issues".into()))
                    .cursor_pointer()
                    .text_color(if shown > 0 { t.warn } else { t.text_muted })
                    .child(format!(
                        "⚠ {shown} issue{}",
                        if shown == 1 { "" } else { "s" }
                    ))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_issues(cx))),
            )
            .when(errors > 0, |d| {
                d.child(format!(
                    "{errors} error{}",
                    if errors == 1 { "" } else { "s" }
                ))
            })
            .when(ignored > 0, |d| d.child(format!("{ignored} ignored")))
            .child(summary)
            .child(div().flex_1())
            .children(notice.map(|n| div().text_color(t.warn).child(n)))
            .child(when)
    }

    pub fn render_welcome(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx).clone();
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Plumb"),
            )
            .child(
                div()
                    .text_color(t.text_muted)
                    .child("Open a repo that keeps its goals, features and specs in intent/."),
            )
            .child(
                Button::new("open", "Open folder")
                    .primary()
                    .keys("⌘O")
                    .on_click(|_, w, cx| {
                        w.dispatch_action(Box::new(crate::app::OpenFolder), cx);
                    }),
            )
            .children(
                self.error
                    .clone()
                    .map(|e| div().max_w(px(520.)).text_color(t.warn).child(e)),
            )
    }
}

fn theme_hover() -> Hsla {
    plumb_ui::theme::c(plumb_ui::tokens::color::BG_HOVER_ROW)
}
