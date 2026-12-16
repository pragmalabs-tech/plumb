//! The Read view (READ-1..7): rendered Markdown with every parsed link styled, status pills,
//! the hover card, and the Links tab.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use plumb_core::EdgeKind;
use plumb_core::render::{Block, BlockKind, Doc, LinkTo};
use plumb_ui::code;
use plumb_ui::tokens::{Tone, size as sz};
use plumb_ui::{
    Button, HoverCard, Look, Pill, RichText, Span, TextBase, caption, id_label, mono, theme, tip,
};

use crate::app::{Goto, HoverKey, Plumb, View};
use crate::present;

/// Link indices above this are problems (`index - PROBLEM`).
const PROBLEM: usize = 1 << 20;

pub(crate) fn ui_spans(b: &Block, doc: &Doc, range: std::ops::Range<usize>) -> Vec<Span> {
    b.spans
        .iter()
        .filter_map(|s| {
            let start = s.range.start.max(range.start);
            let end = s.range.end.min(range.end);
            (start < end).then(|| {
                let broken = s
                    .link
                    .and_then(|l| doc.links.get(l))
                    .is_some_and(|l| l.broken.is_some());
                let look = if s.problem.is_some() {
                    Look::Warn
                } else if s.link.is_some() {
                    if broken { Look::Broken } else { Look::Link }
                } else if s.id {
                    Look::Id
                } else if s.code {
                    Look::Code
                } else {
                    Look::Plain
                };
                Span {
                    range: start - range.start..end - range.start,
                    bold: s.bold,
                    italic: s.italic,
                    look,
                    highlight: false,
                    link: s.link.or(s.problem.map(|p| PROBLEM + p)),
                }
            })
        })
        .collect()
}

impl Plumb {
    #[allow(clippy::too_many_arguments)]
    fn rich(
        &self,
        id: impl Into<ElementId>,
        path: &str,
        b: &Block,
        doc: &Doc,
        range: std::ops::Range<usize>,
        base: TextBase,
        order: u64,
        cx: &mut Context<Self>,
    ) -> RichText {
        let text = b.text.get(range.clone()).unwrap_or("").to_owned();
        let spans = ui_spans(b, doc, range);
        // READ-12: every run of text joins the window's selection, in reading order.
        let sel = self.tabs.iter().find(|t| t.path == path).map(|tab| {
            let color = theme(cx).selection;
            tab.sel.run(order, color, cx.entity().downgrade(), cx)
        });
        let click = cx.entity().downgrade();
        let hover = cx.entity().downgrade();
        let p1 = path.to_owned();
        let p2 = path.to_owned();
        RichText::new(id, text, spans, base)
            .when_some(sel, |r, sel| r.selectable(sel))
            .on_click(move |link, w, cx| {
                let _ = click.update(cx, |this, cx| this.follow(&p1, link, w, cx));
            })
            .on_hover(move |link, pos, _, cx| {
                let key = link.map(|l| {
                    if l >= PROBLEM {
                        HoverKey::Problem(p2.clone(), l - PROBLEM)
                    } else {
                        HoverKey::Link(p2.clone(), l)
                    }
                });
                let _ = hover.update(cx, |this, cx| {
                    this.link_under = key.clone();
                    this.hover_at(key, pos, cx)
                });
            })
    }

    pub fn render_read(
        &mut self,
        ix: usize,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = theme(cx).clone();
        let Some(doc) = self.doc(ix, cx) else {
            return div()
                .p(px(20.))
                .text_color(t.text_muted)
                .child("This file can't be read.")
                .into_any_element();
        };
        let Some(tab) = self.tabs.get(ix) else {
            return div().into_any_element();
        };
        let (path, flash, scroll) = (tab.path.clone(), tab.flash, tab.scroll.clone());
        let focus = tab.sel.focus.clone();
        // A new rendering of the file: what the runs had selected no longer applies.
        {
            let mut shown = tab.sel.doc.borrow_mut();
            if !shown.as_ref().is_some_and(|d| std::rc::Rc::ptr_eq(d, &doc)) {
                *shown = Some(doc.clone());
                tab.sel.reset();
            }
        }
        let mut graph_status: Vec<(usize, String, Tone, String)> = {
            let g = self.project(cx).map(|p| p.ws.graph());
            doc.blocks
                .iter()
                .enumerate()
                .filter_map(|(bi, b)| {
                    let n = g?.node(b.defines.as_deref()?)?;
                    let w = present::what(n)?;
                    Some((
                        bi,
                        w.status.to_string(),
                        present::tone(&w.status),
                        present::evidence(w),
                    ))
                })
                .collect()
        };
        // DECIDE-1: a decision's title says whether it is open or decided, by whom and when.
        if let Some(pill) = self
            .project(cx)
            .and_then(|p| present::decision_pill(p.ws.graph(), &path))
            && let Some(bi) = doc
                .blocks
                .iter()
                .position(|b| b.kind == plumb_core::render::BlockKind::Heading(1))
        {
            graph_status.push((bi, pill.0, pill.1, pill.2));
        }
        let mut children: Vec<AnyElement> = Vec::with_capacity(doc.blocks.len());
        for (bi, b) in doc.blocks.iter().enumerate() {
            let pill = graph_status
                .iter()
                .find(|s| s.0 == bi)
                .map(|(_, status, tone, ev)| {
                    div()
                        .id(("pill", bi))
                        .flex_none()
                        .pt(px(2.))
                        .child(Pill::new(status.clone(), *tone))
                        .tooltip(tip(ev.clone()))
                });
            let el = self.block_el(&path, bi, b, &doc, pill, cx);
            let me = cx.entity().downgrade();
            children.push(
                div()
                    .id(("block", bi))
                    .max_w(px(780.))
                    .rounded(px(3.))
                    .when(flash == Some(bi), |d| d.bg(t.bg_selected))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, w, cx| {
                            // READ-16: on a selection, the selection's menu; else a link's.
                            if let Some(items) = this.selection_menu(ix, cx) {
                                cx.stop_propagation();
                                this.show_menu(ev.position, items, w, cx);
                            } else if let Some(items) = this.link_menu(cx) {
                                cx.stop_propagation();
                                this.show_menu(ev.position, items, w, cx);
                            }
                        }),
                    )
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        let _ = me.update(cx, |this, _| {
                            if let Some(tab) = this.tabs.get_mut(ix) {
                                tab.current = Some(bi);
                            }
                        });
                    })
                    .child(el)
                    .into_any_element(),
            );
        }
        let unplaced: Vec<String> = doc
            .problems
            .iter()
            .filter(|p| !p.shown)
            .map(|p| format!("{} · {}", p.code.as_str(), p.message))
            .collect();
        div()
            .id(("read", ix))
            .key_context("Read")
            .track_focus(&focus)
            .on_mouse_down(MouseButton::Left, move |_, w, cx| focus.focus(w, cx))
            .on_action(cx.listener(move |this, _: &crate::app::SelectAll, _, cx| {
                if let Some(tab) = this.tabs.get(ix) {
                    tab.sel.select_all(cx);
                }
                cx.notify();
            }))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .px(px(40.))
            .py(px(24.))
            .when(!unplaced.is_empty(), |d| {
                d.child(
                    div()
                        .max_w(px(780.))
                        .mb(px(12.))
                        .p(px(8.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(t.warn)
                        .text_size(px(12.))
                        .text_color(t.warn)
                        .children(unplaced),
                )
            })
            .children(children)
            .into_any_element()
    }

    pub(crate) fn block_el(
        &self,
        path: &str,
        bi: usize,
        b: &Block,
        doc: &Doc,
        pill: Option<Stateful<Div>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx).clone();
        let all = 0..b.text.len();
        let prose = TextBase::prose(cx);
        let run = bi as u64 * crate::selection::RUNS;
        match &b.kind {
            BlockKind::Meta => div()
                .pl(px(10.))
                .border_l_2()
                .border_color(t.border_strong)
                .child(self.rich(
                    ("t", bi),
                    path,
                    b,
                    doc,
                    all,
                    TextBase::mono(cx).color(t.text_muted),
                    run,
                    cx,
                ))
                .into_any_element(),
            BlockKind::Heading(level) => {
                let (size, top) = match level {
                    1 => (26., 6.),
                    2 => (19., 22.),
                    _ => (16., 14.),
                };
                div()
                    .pt(px(top))
                    .pb(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(div().min_w_0().child(self.rich(
                        ("t", bi),
                        path,
                        b,
                        doc,
                        all,
                        prose.size(size).weight(FontWeight::SEMIBOLD),
                        run,
                        cx,
                    )))
                    // A decision's open/decided pill sits on its title (DECIDE-1).
                    .children(pill)
                    .into_any_element()
            }
            BlockKind::Para => div()
                .pb(px(10.))
                .child(self.rich(("t", bi), path, b, doc, all, prose, run, cx))
                .into_any_element(),
            BlockKind::Item { depth } => div()
                .flex()
                .gap(px(8.))
                .pb(px(5.))
                .pl(px(18. * (*depth as f32 - 1.).max(0.)))
                .child(
                    div()
                        .flex_none()
                        .w(px(10.))
                        .text_color(t.text_faint)
                        .child(if *depth > 1 { "◦" } else { "•" }),
                )
                .child(div().flex_1().min_w_0().child(self.rich(
                    ("t", bi),
                    path,
                    b,
                    doc,
                    all,
                    prose,
                    run,
                    cx,
                )))
                .children(pill)
                .into_any_element(),
            BlockKind::Code {
                mermaid: Some(Ok(chart)),
                ..
            } => {
                // READ-10: a flowchart drawn as boxes and arrows; wide ones scroll sideways.
                let copied = self.copied.as_ref() == Some(&(path.to_owned(), bi));
                let text = b.text.clone();
                let key = (path.to_owned(), bi);
                div()
                    .mb(px(10.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .h(px(26.))
                            .pl(px(10.))
                            .pr(px(4.))
                            .border_b_1()
                            .border_color(t.border)
                            .child(mono("mermaid", cx).text_color(t.text_faint))
                            .child(div().flex_1())
                            .child(
                                Button::new(("copy", bi), if copied { "Copied" } else { "Copy" })
                                    .kind(plumb_ui::ButtonKind::Ghost)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_code(text.clone(), key.clone(), cx)
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id(("diagram", bi))
                            .overflow_x_scroll()
                            .flex()
                            .justify_center()
                            .p(px(8.))
                            .child(present::diagram(chart)),
                    )
                    .into_any_element()
            }
            BlockKind::Code { lang, mermaid } => {
                // READ-11: Mermaid that can't be drawn shows as code, under one line saying why.
                let why = match mermaid {
                    Some(Err(p)) => Some(present::mermaid_problem(p, b.line)),
                    _ => None,
                };
                // READ-8: the language at the top right and the code coloured by it; no
                // label and plain text when Plumb doesn't know the language.
                let known = lang
                    .as_deref()
                    .filter(|l| code::known_language(l).is_some());
                let colors = known
                    .map(|l| code::colors(l, &b.text, cx).to_vec())
                    .unwrap_or_default();
                // READ-9: Copy puts the code on the clipboard; long lines scroll sideways.
                let copied = self.copied.as_ref() == Some(&(path.to_owned(), bi));
                let text = b.text.strip_suffix('\n').unwrap_or(&b.text).to_owned();
                let key = (path.to_owned(), bi);
                div()
                    .mb(px(10.))
                    .rounded(px(4.))
                    .bg(t.bg_chrome)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .h(px(26.))
                            .pl(px(10.))
                            .pr(px(4.))
                            .border_b_1()
                            .border_color(t.border)
                            .children(
                                known.map(|l| mono(l.to_owned(), cx).text_color(t.text_faint)),
                            )
                            .children(why.map(|w| {
                                div()
                                    .pl(px(10.))
                                    .text_size(px(12.))
                                    .text_color(t.warn)
                                    .child(w)
                            }))
                            .child(div().flex_1())
                            .child(
                                Button::new(("copy", bi), if copied { "Copied" } else { "Copy" })
                                    .kind(plumb_ui::ButtonKind::Ghost)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_code(text.clone(), key.clone(), cx)
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id(("code", bi))
                            .overflow_x_scroll()
                            .whitespace_nowrap()
                            .p(px(10.))
                            .child(
                                self.rich(
                                    ("t", bi),
                                    path,
                                    b,
                                    doc,
                                    all,
                                    TextBase::mono(cx),
                                    run,
                                    cx,
                                )
                                .colors(colors),
                            ),
                    )
                    .into_any_element()
            }
            BlockKind::Rule => div().my(px(12.)).h(px(1.)).bg(t.border).into_any_element(),
            BlockKind::Row { header, cells } => div()
                .flex()
                .border_b_1()
                .border_color(t.border)
                .when(*header, |d| d.bg(t.bg_chrome))
                .children(cells.iter().enumerate().map(|(ci, c)| {
                    let base = TextBase::ui(cx).weight(if *header {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    });
                    div()
                        .flex_1()
                        .min_w_0()
                        .px(px(8.))
                        .py(px(4.))
                        .child(self.rich(
                            SharedString::from(format!("c{bi}-{ci}")),
                            path,
                            b,
                            doc,
                            c.clone(),
                            base,
                            run + ci as u64,
                            cx,
                        ))
                }))
                .into_any_element(),
        }
    }

    /// A click on a link in a rendered file.
    pub fn follow(&mut self, path: &str, link: usize, window: &mut Window, cx: &mut Context<Self>) {
        if link >= PROBLEM {
            return;
        }
        let Some(ix) = self.tabs.iter().position(|t| t.path == path) else {
            return;
        };
        let Some(doc) = self.doc(ix, cx) else { return };
        let Some(l) = doc.links.get(link).cloned() else {
            return;
        };
        self.hover = Default::default();
        self.go_to(&l.to, window, cx);
    }

    /// READ-16: the menu for the selection in tab `ix`, if it has one: Copy, Copy as
    /// Markdown (the source lines it covers) and Send to terminal (its place).
    fn selection_menu(
        &mut self,
        ix: usize,
        cx: &mut Context<Self>,
    ) -> Option<Vec<(plumb_ui::MenuItem, crate::menus::Cmd)>> {
        use crate::menus::Cmd;
        use crate::selection as s;
        let tab = self.tabs.get(ix)?;
        let path = tab.path.clone();
        let picked = tab.sel.picked.borrow().clone();
        if picked.is_empty() {
            return None;
        }
        let doc = self.doc(ix, cx)?;
        let text = s::copy_text(&doc, &picked);
        let file = self.project(cx).and_then(|p| {
            p.ws.text(&path)
                .map(str::to_owned)
                .or_else(|| std::fs::read_to_string(p.abs(&path)).ok())
        })?;
        let at = s::lines(&doc, &picked, &file)?;
        Some(vec![
            (plumb_ui::MenuItem::new("Copy"), Cmd::Copy(text)),
            (
                plumb_ui::MenuItem::new("Copy as Markdown"),
                Cmd::Copy(s::markdown(&file, at)),
            ),
            (
                plumb_ui::MenuItem::new("Send to terminal").separated(),
                Cmd::SendToTerminal(s::place(&path, at)),
            ),
        ])
    }

    /// The right-click menu for the ID link under the mouse, if there is one (MENU-3).
    fn link_menu(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<Vec<(plumb_ui::MenuItem, crate::menus::Cmd)>> {
        let Some(HoverKey::Link(path, l)) = self.link_under.clone() else {
            return None;
        };
        let ix = self.tabs.iter().position(|t| t.path == path)?;
        let doc = self.doc(ix, cx)?;
        match &doc.links.get(l)?.to {
            LinkTo::Node { id, file, line } => {
                Some(crate::menus::for_node(id, &format!("{file}:{line}")))
            }
            _ => None,
        }
    }

    /// READ-9: puts a code block's text on the clipboard and shows "Copied" for a second.
    pub fn copy_code(&mut self, text: String, key: (String, usize), cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = Some(key);
        self.copied_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(1))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.copied = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub fn go_to(&mut self, to: &LinkTo, window: &mut Window, cx: &mut Context<Self>) {
        match to {
            LinkTo::Node { id, file, .. } => self.open(file, Goto::Id(id.clone()), window, cx),
            LinkTo::File { path, line } => self.open(
                path,
                if *line > 1 {
                    Goto::Line(*line)
                } else {
                    Goto::Top
                },
                window,
                cx,
            ),
            LinkTo::Url { url } => cx.open_url(url),
            LinkTo::Nowhere => {}
        }
    }

    pub fn hover_at(&mut self, key: Option<HoverKey>, pos: Point<Pixels>, cx: &mut Context<Self>) {
        match key {
            Some(k) => {
                if self.hover.shown.as_ref().is_some_and(|(s, _)| *s == k)
                    || self.hover.pending.as_ref() == Some(&k)
                {
                    return;
                }
                self.hover.pending = Some(k.clone());
                self.hover.task = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(sz::HOVER_DELAY_MS))
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        if this.hover.pending.as_ref() == Some(&k) {
                            this.hover.pending = None;
                            this.hover.shown = Some((k, pos));
                            cx.notify();
                        }
                    });
                }));
            }
            None => {
                self.hover.pending = None;
                if self.hover.shown.is_some() {
                    self.close_hover_soon(cx);
                } else {
                    self.hover.task = None;
                }
            }
        }
    }

    fn close_hover_soon(&mut self, cx: &mut Context<Self>) {
        self.hover.task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let _ = this.update(cx, |this, cx| {
                if !this.hover.over_card && this.hover.pending.is_none() {
                    this.hover.shown = None;
                    cx.notify();
                }
            });
        }));
    }

    /// The issue index in the graph for a problem or broken link shown in a file.
    fn issue_for(&self, path: &str, line: u32, col: u32, message: &str, cx: &App) -> Option<usize> {
        let g = self.project(cx)?.ws.graph();
        g.issues.iter().position(|i| {
            &*i.file == path && ((i.pos.line == line && i.pos.col == col) || i.message == message)
        })
    }

    pub fn render_hover_card(
        &mut self,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let (key, pos) = self.hover.shown.clone()?;
        let t = theme(cx).clone();
        let mut card = HoverCard::new();
        match &key {
            HoverKey::Link(path, li) => {
                let ix = self.tabs.iter().position(|t| t.path == *path)?;
                let doc = self.doc(ix, cx)?;
                let link = doc.links.get(*li)?.clone();
                if let Some(msg) = &link.broken {
                    let issue = self.issue_for(path, 0, 0, msg, cx);
                    card = card
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(id_label(link.label.clone(), cx))
                                .child(Pill::new("broken link", Tone::Warn)),
                        )
                        .child(div().text_color(t.warn).child(msg.clone()))
                        .child(div().flex().gap(px(6.)).child(self.fix_button(issue, cx)));
                } else {
                    card = self.link_card(card, &link.to, &link.label, cx);
                }
            }
            HoverKey::Id(id) => {
                let to = present::link_to(self.project(cx)?.ws.graph().node(id)?);
                card = self.link_card(card, &to, id, cx);
            }
            HoverKey::Problem(path, pi) => {
                let ix = self.tabs.iter().position(|t| t.path == *path)?;
                let doc = self.doc(ix, cx)?;
                let p = doc.problems.get(*pi)?.clone();
                let issue = self.issue_for(path, p.line, p.col, &p.message, cx);
                card = card
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(Pill::new(p.code.as_str(), Tone::Warn))
                            .child(div().flex_1())
                            .child(
                                mono(
                                    format!(
                                        "{}:{}",
                                        path.rsplit('/').next().unwrap_or(path),
                                        p.line
                                    ),
                                    cx,
                                )
                                .text_color(t.text_muted),
                            ),
                    )
                    .child(p.message.clone())
                    .child(div().flex().gap(px(6.)).child(self.fix_button(issue, cx)));
            }
        }
        let me = cx.entity().downgrade();
        Some(
            deferred(
                anchored()
                    .position(pos + point(px(-12.), px(16.)))
                    .snap_to_window_with_margin(px(8.))
                    .child(
                        div()
                            .id("hover-card")
                            .occlude()
                            .on_hover(move |hovered, _, cx| {
                                let _ = me.update(cx, |this, cx| {
                                    this.hover.over_card = *hovered;
                                    if !*hovered {
                                        this.close_hover_soon(cx);
                                    }
                                });
                            })
                            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                                this.hover = Default::default();
                                cx.notify();
                            }))
                            .child(card),
                    ),
            )
            .with_priority(1),
        )
    }

    fn fix_button(&self, issue: Option<usize>, cx: &mut Context<Self>) -> Button {
        Button::new("card-fix", "Fix with Claude")
            .primary()
            .disabled(issue.is_none())
            .on_click(cx.listener(move |this, _, w, cx| {
                if let Some(i) = issue {
                    this.hover = Default::default();
                    this.issue_filter = None;
                    this.select_issue(i, w, cx);
                    this.set_view(View::Issues, cx);
                }
            }))
    }

    fn link_card(
        &mut self,
        card: HoverCard,
        to: &LinkTo,
        label: &str,
        cx: &mut Context<Self>,
    ) -> HoverCard {
        let t = theme(cx).clone();
        let to2 = to.clone();
        let open = Button::new("card-open", "Open")
            .keys("↵")
            .on_click(cx.listener(move |this, _, w, cx| {
                this.hover = Default::default();
                this.go_to(&to2, w, cx);
            }));
        match to {
            LinkTo::Node { id, file, line } => {
                let Some(g) = self.project(cx).map(|p| p.ws.graph()) else {
                    return card;
                };
                let Some(n) = g.node(id) else { return card };
                let what = present::what(n);
                let text = what.map_or_else(
                    || n.title.clone().unwrap_or_default().to_string(),
                    |w| w.text.to_string(),
                );
                let clashes = present::clashes(g, id);
                let status =
                    what.map(|w| Pill::new(w.status.to_string(), present::tone(&w.status)));
                let place = format!("{file}:{line}");
                let short = format!("{}:{line}", file.rsplit('/').next().unwrap_or(file));
                let id2 = id.clone();
                card.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(id_label(id.to_string(), cx))
                        .children(status)
                        .child(div().flex_1())
                        .child(mono(short, cx).text_color(t.text_muted)),
                )
                .child(
                    div()
                        .font_family(t.prose_font.clone())
                        .text_size(px(14.))
                        .child(text),
                )
                .children(clashes.into_iter().map(|c| {
                    div()
                        .text_size(px(12.))
                        .text_color(t.warn)
                        .child(format!("Clashes with {c}"))
                }))
                .child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .child(open)
                        .child(
                            Button::new("card-tree", "Show in tree").on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.hover = Default::default();
                                    this.selected_node = Some(id2.clone());
                                    this.tree_reveal = true;
                                    this.set_view(View::Tree, cx);
                                },
                            )),
                        )
                        .child(
                            Button::new("card-term", "Send to terminal").on_click(cx.listener(
                                move |this, _, w, cx| {
                                    this.hover = Default::default();
                                    this.type_in_terminal(&place, w, cx);
                                },
                            )),
                        ),
                )
            }
            LinkTo::File { path, .. } => {
                let html = path.ends_with(".html");
                card.child(mono(path.clone(), cx))
                    .child(div().flex().gap(px(6.)).child(if html {
                        let p = path.clone();
                        Button::new("card-open", "Open in browser").on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.hover = Default::default();
                                this.open(&p, Goto::Top, w, cx);
                            },
                        ))
                    } else {
                        open
                    }))
            }
            LinkTo::Url { url } => {
                card.child(mono(url.clone(), cx))
                    .child(div().flex().gap(px(6.)).child(
                        Button::new("card-open", "Open in browser").on_click({
                            let u = url.clone();
                            move |_, _, cx| cx.open_url(&u)
                        }),
                    ))
            }
            LinkTo::Nowhere => card.child(mono(label.to_owned(), cx)),
        }
    }

    /// The Links tab: what this file points to and what points to it, by kind (READ-7).
    pub fn render_links_panel(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let Some(path) = self.tabs.get(self.active).map(|t| t.path.clone()) else {
            return div()
                .p(px(12.))
                .text_color(t.text_muted)
                .child("No file open.")
                .into_any_element();
        };
        let Some(g) = self.project(cx).map(|p| p.ws.graph()) else {
            return div().into_any_element();
        };
        let mine: Vec<&str> = g
            .nodes
            .iter()
            .filter(|n| *n.file == *path)
            .map(|n| &*n.id)
            .collect();
        let from_here = |e: &&plumb_core::Edge| {
            e.file.as_deref() == Some(path.as_str())
                || (e.file.is_none() && mine.contains(&&*e.from))
        };
        let mut out: Vec<(String, Vec<String>)> = vec![];
        let mut inc: Vec<(String, Vec<String>)> = vec![];
        let add = |groups: &mut Vec<(String, Vec<String>)>, kind: EdgeKind, id: &str| {
            let name = kind_name(kind);
            match groups.iter_mut().find(|(k, _)| *k == name) {
                Some((_, v)) => {
                    if !v.iter().any(|x| x == id) {
                        v.push(id.to_owned());
                    }
                }
                None => groups.push((name, vec![id.to_owned()])),
            }
        };
        for e in g.edges.iter().filter(|e| e.kind != EdgeKind::Contains) {
            if from_here(&e) {
                if !mine.contains(&&*e.to) {
                    add(&mut out, e.kind, &e.to);
                }
            } else if mine.contains(&&*e.to) {
                add(&mut inc, e.kind, &e.from);
            }
        }
        let mut rows: Vec<AnyElement> = vec![];
        let mut n = 0usize;
        for (title, groups) in [("Points to", out), ("Points here", inc)] {
            rows.push(
                div()
                    .px(px(12.))
                    .pt(px(12.))
                    .pb(px(4.))
                    .child(caption(title, cx))
                    .into_any_element(),
            );
            if groups.is_empty() {
                rows.push(
                    div()
                        .px(px(12.))
                        .text_color(t.text_faint)
                        .child("Nothing")
                        .into_any_element(),
                );
            }
            for (kind, ids) in groups {
                rows.push(
                    div()
                        .px(px(12.))
                        .pt(px(6.))
                        .text_size(px(11.))
                        .text_color(t.text_faint)
                        .child(kind)
                        .into_any_element(),
                );
                for id in ids {
                    let node = g.node(&id);
                    let place = node.map(present::place).unwrap_or_default();
                    let to = node.map(|n| match n.kind {
                        plumb_core::NodeKind::Design
                        | plumb_core::NodeKind::Component
                        | plumb_core::NodeKind::Doc => LinkTo::File {
                            path: n.file.to_string(),
                            line: 1,
                        },
                        _ => LinkTo::Node {
                            id: n.id.clone(),
                            file: n.file.clone(),
                            line: n.span.map_or(1, |s| s.line),
                        },
                    });
                    n += 1;
                    rows.push(
                        plumb_ui::Row::new(("link", n))
                            .child(id_label(id.clone(), cx))
                            .child(div().flex_1())
                            .child(mono(place, cx).text_color(t.text_faint))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                if let Some(to) = &to {
                                    this.go_to(to, w, cx);
                                }
                            }))
                            .into_any_element(),
                    );
                }
            }
        }
        div()
            .id("links-panel")
            .flex_1()
            .overflow_y_scroll()
            .children(rows)
            .into_any_element()
    }
}

pub fn kind_name(kind: EdgeKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}
