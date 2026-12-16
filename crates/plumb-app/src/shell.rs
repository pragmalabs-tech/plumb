//! The frame every view shares: title bar, project panel, tabs, dock and status bar
//! (v1-scope "Layout").

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use plumb_ui::tokens::size as sz;
use plumb_ui::{
    Button, Segment, Segmented, TabItem, TabStrip, caption, mono, status_bar, theme, title_bar,
    title_bar_control,
};

use crate::app::{DockTab, Goto, Mode, Plumb, View};

fn ago(d: std::time::Duration) -> String {
    match d.as_secs() {
        0..=4 => "just now".into(),
        s @ 5..=59 => format!("{s} s ago"),
        s @ 60..=3599 => format!("{} min ago", s / 60),
        s => format!("{} h ago", s / 3600),
    }
}

/// The project panel's width, for views that lay themselves out.
pub const PROJECT_PANEL_W: f32 = sz::PROJECT_PANEL;

impl Plumb {
    pub fn render_title_bar(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx).clone();
        let (name, branch, issues) = match self.project(cx) {
            Some(p) => (
                p.name(),
                p.branch.clone(),
                p.ws.graph().issues.iter().filter(|i| !i.ignored).count(),
            ),
            None => ("Plumb".into(), None, 0),
        };
        let this = cx.entity().downgrade();
        let selected = match self.view {
            View::Read => 0,
            View::Tree => 1,
            View::Issues => 2,
            View::Designs => 3,
            View::Project => 4,
            View::Board => 5,
            View::Agents => 6,
        };
        let has_project = self.project.is_some();
        title_bar(cx)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
            .children(branch.map(|b| mono(format!("⎇ {b}"), cx).text_color(t.text_muted)))
            .child(div().flex_1())
            .when(has_project, |d| {
                d.child(title_bar_control(
                    Segmented::new(
                        "views",
                        vec![
                            Segment::new("Read"),
                            Segment::new("Tree"),
                            Segment::new("Issues").badge(issues.to_string()),
                            Segment::new("Designs"),
                            Segment::new("Project"),
                            Segment::new("Board"),
                            Segment::new("Agents"),
                        ],
                        selected,
                    )
                    .on_select(move |i, _, cx| {
                        let view = match i {
                            0 => Some(View::Read),
                            1 => Some(View::Tree),
                            2 => Some(View::Issues),
                            3 => Some(View::Designs),
                            4 => Some(View::Project),
                            5 => Some(View::Board),
                            6 => Some(View::Agents),
                            _ => None,
                        };
                        if let Some(v) = view {
                            let _ = this.update(cx, |this, cx| this.set_view(v, cx));
                        }
                    }),
                ))
            })
            .child(div().flex_1())
            .when(has_project, |d| {
                let on = self.dock_shows();
                d.child(title_bar_control(
                    Button::new("terminal-toggle", "Terminal")
                        .keys("⌃`")
                        .kind(if on {
                            plumb_ui::ButtonKind::Default
                        } else {
                            plumb_ui::ButtonKind::Ghost
                        })
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.dock_open = !this.dock_shows();
                            if this.dock_open && !this.view.has_panel() {
                                this.dock_tab = DockTab::Terminal;
                                this.ensure_terminal(w, cx);
                            }
                            cx.notify();
                        })),
                ))
            })
    }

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
                            this.issue_filter = Some(filter_path.clone());
                            this.set_view(View::Issues, cx);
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
            View::Tree => self.render_tree(window, cx).into_any_element(),
            View::Issues => self.render_issues(window, cx).into_any_element(),
            View::Designs => self.render_designs(window, cx),
            View::Project => self.render_project(window, cx),
            View::Board => self.render_board(cx),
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
        let panel = match (self.view, mode) {
            (View::Read, Some(Mode::Source)) => Some("Intent"),
            (View::Read, _) => Some("Links"),
            (View::Tree, _) => Some("Selected"),
            (View::Issues, _) => Some("Fix with Claude"),
            (View::Designs, _) => Some("Design"),
            (View::Project | View::Board, _) => None,
            (View::Agents, _) => Some("Set up"),
        };
        // Where the terminal's tab is.
        let terminal = usize::from(panel.is_some());
        let active = match self.dock_tab {
            DockTab::Panel => 0,
            DockTab::Terminal => terminal,
        };
        let tabs = panel.into_iter().chain(["Terminal"]).map(TabItem::new);
        let this = cx.entity().downgrade();
        let body = match self.dock_tab {
            DockTab::Panel => match (self.view, mode) {
                (View::Read, Some(Mode::Source)) => {
                    self.render_intent_panel(window, cx).into_any_element()
                }
                (View::Read, _) => self.render_links_panel(window, cx).into_any_element(),
                (View::Tree, _) => self.render_selected_panel(window, cx).into_any_element(),
                (View::Issues, _) => self.render_fix_panel(window, cx).into_any_element(),
                (View::Designs, _) => self.render_design_panel(window, cx),
                (View::Project | View::Board, _) => div().into_any_element(),
                (View::Agents, _) => self.render_agent_panel(cx),
            },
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
                TabStrip::new("dock-tabs", tabs.collect(), Some(active)).on_select(
                    move |i, w, cx| {
                        let _ = this.update(cx, |this, cx| {
                            this.dock_tab = if i < terminal {
                                DockTab::Panel
                            } else {
                                DockTab::Terminal
                            };
                            if this.dock_tab == DockTab::Terminal {
                                this.ensure_terminal(w, cx);
                            }
                            cx.notify();
                        });
                    },
                ),
            )
            .child(div().flex().flex_col().flex_1().min_h_0().child(body))
    }

    /// Whether the dock is on screen. Project and Board have no panel of their own, and need the
    /// room, so there only the terminal opens it.
    pub fn dock_shows(&self) -> bool {
        self.dock_open && (self.view.has_panel() || self.dock_tab == DockTab::Terminal)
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
        status_bar(cx)
            .child(
                div()
                    .id("status-issues")
                    .cursor_pointer()
                    .text_color(if shown > 0 { t.warn } else { t.text_muted })
                    .child(format!(
                        "⚠ {shown} issue{}",
                        if shown == 1 { "" } else { "s" }
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.issue_filter = None;
                        this.set_view(View::Issues, cx);
                    })),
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
