//! The Designs view (M13): every design in the repo as a card, with its states and the
//! specs and rules it links to (DESIGNS-1).

use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::*;
use plumb_core::NodeKind;
use plumb_ui::{Button, Pill, Segment, Segmented, caption, id_label, mono, theme};

use std::collections::HashMap;
use std::path::PathBuf;

use gpui_kit::prelude::FluentBuilder as _;

use crate::app::{DockTab, Goto, Plumb, View};
use crate::present;
use crate::thumbs;

const CARD_W: f32 = 300.;
/// The height of a card's picture; the picture is as wide as the card, so this is its top.
const PICTURE_H: f32 = 150.;

impl Plumb {
    /// DESIGNS-7: writes `<intent>/designs/<spec>.html`, a design that shows the spec, and
    /// opens it in Source. It never overwrites a file that is already there.
    pub fn new_design(
        &mut self,
        spec: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = self.project.clone() else {
            return;
        };
        let (name, html) = plumb_core::patch::new_design(spec, text);
        let result = project.update(cx, |p, cx| {
            let path = format!("{}/designs/{name}", p.ws.config().root);
            if p.abs(&path).exists() {
                return Err(format!("{path} already exists; Plumb didn't change it."));
            }
            if let Some(dir) = p.abs(&path).parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{path}: {e}"))?;
            }
            p.save(&path, html, cx).map(|()| path)
        });
        match result {
            Ok(path) => {
                self.notice = Some(format!("Wrote {path}"));
                self.open_tab(&path, Goto::Top, window, cx);
            }
            Err(e) => self.notice = Some(e),
        }
        cx.notify();
    }

    /// DESIGNS-8: the picture of each design that has one, by design name. Pictures not made
    /// yet are started on background threads, and the view redraws as each one lands.
    fn design_pictures(&mut self, cx: &mut Context<Self>) -> HashMap<String, PathBuf> {
        let mut ready = HashMap::new();
        if !thumbs::SUPPORTED {
            return ready;
        }
        let Some(p) = self.project(cx) else {
            return ready;
        };
        let mut todo: Vec<(PathBuf, PathBuf)> = vec![];
        for n in
            p.ws.graph()
                .nodes
                .iter()
                .filter(|n| n.kind == NodeKind::Design)
        {
            let Some(out) =
                p.ws.text(&n.file)
                    .and_then(|t| thumbs::path_for(&n.file, t))
            else {
                continue;
            };
            if out.exists() {
                ready.insert(n.id.to_string(), out);
            } else if !self.pictures_pending.contains(&out) && !self.pictures_failed.contains(&out)
            {
                todo.push((p.abs(&n.file), out));
            }
        }
        for (abs, out) in todo {
            self.pictures_pending.insert(out.clone());
            let task = cx.background_executor().spawn({
                let out = out.clone();
                async move { thumbs::make(&abs, &out) }
            });
            cx.spawn(async move |this, cx| {
                let made = task.await;
                let _ = this.update(cx, |this, cx| {
                    this.pictures_pending.remove(&out);
                    if made.is_err() {
                        this.pictures_failed.insert(out);
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        ready
    }

    /// The filter box, made the first time the view is drawn.
    pub fn design_filter(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some((f, _)) = &self.design_filter {
            return f.clone();
        }
        let f = cx.new(|cx| InputState::new(window, cx).placeholder("Filter: name, spec, rule…"));
        let sub = cx.subscribe(&f, |_, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        });
        self.design_filter = Some((f.clone(), sub));
        f
    }

    pub fn render_designs(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let filter = self.design_filter(window, cx);
        let pictures = self.design_pictures(cx);
        let query = filter.read(cx).value().to_string();
        let Some(p) = self.project(cx) else {
            return div().into_any_element();
        };
        let g = p.ws.graph();
        let all = present::design_cards(g, &p.ws.status_order());
        let total = all.len();
        let cards: Vec<_> = all
            .into_iter()
            .filter(|c| present::design_matches(c, &query))
            .collect();
        let count = if cards.len() == total {
            format!("{total} designs")
        } else {
            format!("{} of {total} designs", cards.len())
        };
        let components = g
            .nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Component)
            .count();
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(32.))
            .px(px(16.))
            .border_b_1()
            .border_color(t.border)
            .child(caption("DESIGNS", cx))
            .child(div().w(px(12.)))
            .child(
                Segmented::new(
                    "design-kind",
                    vec![Segment::new("Screens"), Segment::new("Components")],
                    usize::from(self.design_components),
                )
                .on_select({
                    let this = cx.entity().downgrade();
                    move |i, _, cx| {
                        let _ = this.update(cx, |this, cx| {
                            this.design_components = i == 1;
                            cx.notify();
                        });
                    }
                }),
            )
            .child(div().flex_1())
            .child(
                // DESIGNS-4: Esc clears the filter.
                div()
                    .w(px(220.))
                    .mr(px(12.))
                    .capture_key_down({
                        let f = filter.clone();
                        move |e: &KeyDownEvent, w, cx| {
                            if e.keystroke.key == "escape" {
                                f.update(cx, |f, cx| f.set_value("", w, cx));
                                cx.stop_propagation();
                            }
                        }
                    })
                    .child(Input::new(&filter).small()),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(t.text_muted)
                    .child(format!("{count} · {components} components")),
            );

        let mut n = 0usize;
        let mut els: Vec<AnyElement> = vec![];
        for (gi, (key, title, ix)) in present::design_groups(g, &cards).into_iter().enumerate() {
            let folded = self.folded_design_groups.contains(&key);
            let k = key.clone();
            els.push(
                div()
                    .id(("design-group", gi))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(24.))
                    .mt(px(if gi == 0 { 0. } else { 12. }))
                    .text_size(px(12.))
                    .text_color(t.text_muted)
                    .child(if folded { "▸" } else { "▾" })
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text)
                            .child(title),
                    )
                    .child(format!("{}", ix.len()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.folded_design_groups.remove(&k) {
                            this.folded_design_groups.insert(k.clone());
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
            );
            if !folded {
                // A design in two groups is drawn in each.
                let row: Vec<AnyElement> = ix
                    .iter()
                    .filter_map(|&i| {
                        let c = cards.get(i)?;
                        let sel = self.selected_design.as_deref() == Some(c.name.as_str());
                        Some(design_card(c, sel, pictures.get(&c.name), g, &mut n, cx))
                    })
                    .collect();
                els.push(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(12.))
                        .children(row)
                        .into_any_element(),
                );
            }
        }
        if self.design_components {
            // DESIGNS-6: component pages, each with its variants and the designs using it.
            els.clear();
            let comps: Vec<_> = present::component_cards(g)
                .into_iter()
                .filter(|c| present::component_matches(c, &query))
                .collect();
            let mut row = div().flex().flex_wrap().gap(px(12.));
            for c in &comps {
                n += 1;
                let file = c.file.clone();
                let mut used = div().flex().flex_wrap().gap(px(6.));
                for d in &c.used_by {
                    n += 1;
                    let to = g.node(d).map(present::link_to);
                    used = used.child(
                        div()
                            .id(("comp-user", n))
                            .px(px(5.))
                            .rounded(px(3.))
                            .bg(t.bg_chrome)
                            .hover(|s| s.bg(t.bg_hover_row))
                            .child(mono(d.clone(), cx).text_color(t.link))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                if let Some(to) = &to {
                                    this.go_to(to, w, cx);
                                }
                            })),
                    );
                }
                if c.used_by.is_empty() {
                    used = used.child(div().text_color(t.text_faint).child("Used by no design"));
                }
                row = row.child(
                    div()
                        .id(("comp-card", n))
                        .w(px(CARD_W))
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .p(px(12.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(t.border)
                        .bg(t.bg_panel)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .child(mono(c.tag.clone(), cx).text_color(t.text))
                                .child(div().flex_1())
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(t.text_faint)
                                        .child(c.title.clone()),
                                ),
                        )
                        .child(div().text_size(px(12.)).text_color(t.text_muted).child(
                            match c.variants.len() {
                                0 => "no variants".to_owned(),
                                1 => format!("1 variant: {}", c.variants.join(", ")),
                                k => format!("{k} variants: {}", c.variants.join(", ")),
                            },
                        ))
                        .child(used)
                        // Double-click opens the component page in the browser.
                        .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                            if ev.click_count() >= 2 {
                                this.open_in_browser(&file, cx);
                            }
                        })),
                );
            }
            if comps.is_empty() {
                row = row.child(div().text_color(t.text_muted).child(
                    "No components. A component page is an HTML file in intent/designs/system/.",
                ));
            }
            els.push(row.into_any_element());
        } else if !cards.is_empty() || total == 0 {
            // DESIGNS-7: the specs lint says need a design, each with New design.
            let needs = present::needs_design(g);
            if !needs.is_empty() {
                let mut list = div()
                    .mt(px(20.))
                    .p(px(12.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(t.border)
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(caption("SPECS THAT NEED A DESIGN · from lint", cx));
                for (id, text) in needs {
                    n += 1;
                    let to = g.node(&id).map(present::link_to);
                    let spec = id.clone();
                    let spec_text = text.clone();
                    list = list.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                div()
                                    .id(("needs-link", n))
                                    .px(px(5.))
                                    .rounded(px(3.))
                                    .bg(t.bg_chrome)
                                    .hover(|s| s.bg(t.bg_hover_row))
                                    .child(id_label(id.clone(), cx))
                                    .on_click(cx.listener(move |this, _, w, cx| {
                                        if let Some(to) = &to {
                                            this.go_to(to, w, cx);
                                        }
                                    })),
                            )
                            .child(div().flex_1().min_w_0().truncate().child(text))
                            .child(Button::new(("new-design", n), "New design").on_click(
                                cx.listener(move |this, _, w, cx| {
                                    this.new_design(&spec, &spec_text, w, cx)
                                }),
                            )),
                    );
                }
                els.push(list.into_any_element());
            }
        }
        if !self.design_components && cards.is_empty() {
            els.push(
                div()
                    .text_color(t.text_muted)
                    .child("No designs yet. A design is an HTML file in intent/designs/.")
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(header)
            .child(
                div()
                    .id("designs")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(16.))
                    .child(div().flex().flex_col().children(els)),
            )
            .into_any_element()
    }

    /// The dock's Design tab (DESIGNS-5): the selected design's states with their specs and
    /// rules, its components and its issues. Every ID and file in it opens.
    pub fn render_design_panel(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let Some(p) = self.project(cx) else {
            return div().into_any_element();
        };
        let g = p.ws.graph();
        let Some(d) = self
            .selected_design
            .as_deref()
            .and_then(|id| present::design_detail(g, id))
        else {
            return div()
                .p(px(12.))
                .text_color(t.text_muted)
                .child("Click a design to see it here. Double-click opens it in the browser.")
                .into_any_element();
        };
        let mut n = 0usize;
        let mut id_link = |id: &String, cx: &Context<Self>| {
            n += 1;
            let to = g.node(id).map(present::link_to);
            div()
                .id(("dpanel-link", n))
                .px(px(5.))
                .rounded(px(3.))
                .bg(t.bg_chrome)
                .hover(|s| s.bg(t.bg_hover_row))
                .child(id_label(id.clone(), cx))
                .on_click(cx.listener(move |this, _, w, cx| {
                    if let Some(to) = &to {
                        this.go_to(to, w, cx);
                    }
                }))
        };
        let section = |title: &str, cx: &Context<Self>| {
            div()
                .pt(px(14.))
                .pb(px(4.))
                .child(caption(title.to_owned(), cx))
        };
        let mut body = div()
            .id("design-panel")
            .flex_1()
            .overflow_y_scroll()
            .p(px(12.))
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(d.title.clone()),
            )
            .child(
                mono(
                    match &d.short_id {
                        Some(s) => format!("{s} · {}", d.file),
                        None => d.file.clone(),
                    },
                    cx,
                )
                .text_color(t.text_faint),
            )
            .child(section("STATES · from data-state", cx));
        for (name, specs, rules) in &d.states {
            let mut row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .py(px(3.))
                .child(div().w(px(80.)).text_color(t.text).child(name.clone()));
            for id in specs.iter().chain(rules) {
                row = row.child(id_link(id, cx));
            }
            if specs.is_empty() && rules.is_empty() {
                row = row.child(div().text_color(t.text_faint).child("no links"));
            }
            body = body.child(row);
        }
        if !d.components.is_empty() {
            body = body.child(section("COMPONENTS · from <sf-*>", cx));
            for (tag, file) in &d.components {
                n += 1;
                let f = file.clone();
                body = body.child(
                    plumb_ui::Row::new(("dpanel-comp", n))
                        .child(mono(tag.clone(), cx).text_color(t.link))
                        .child(div().flex_1())
                        .child(
                            // `system/input.html`: the folder and name are enough here.
                            mono(
                                file.as_deref().map_or("no page".into(), |f| {
                                    f.rsplit('/')
                                        .take(2)
                                        .collect::<Vec<_>>()
                                        .into_iter()
                                        .rev()
                                        .collect::<Vec<_>>()
                                        .join("/")
                                }),
                                cx,
                            )
                            .text_color(t.text_faint),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            if let Some(f) = &f {
                                this.open(f, Goto::Top, w, cx);
                            }
                        })),
                );
            }
        }
        if !d.issues.is_empty() {
            body = body.child(section("ISSUES", cx));
            for (ix, message) in &d.issues {
                n += 1;
                let ix = *ix;
                body = body.child(
                    div()
                        .id(("dpanel-issue", n))
                        .py(px(3.))
                        .rounded(px(3.))
                        .text_color(t.warn)
                        .hover(|s| s.bg(t.bg_hover_row))
                        .child(format!("⚠ {message}"))
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.issue_filter = None;
                            this.set_view(View::Issues, cx);
                            this.select_issue(ix, w, cx);
                        })),
                );
            }
        }
        body.into_any_element()
    }
}

/// One design's card: name, summary, its specs and rules as links, and its issues
/// (DESIGNS-1, DESIGNS-2). `n` numbers the clickable parts so their ids stay unique.
fn design_card(
    c: &present::DesignCard,
    selected: bool,
    picture: Option<&PathBuf>,
    g: &plumb_core::Graph,
    n: &mut usize,
    cx: &Context<Plumb>,
) -> AnyElement {
    let t = theme(cx).clone();
    let mut links = div().flex().flex_wrap().gap(px(6.));
    for id in c.specs.iter().chain(&c.rules) {
        *n += 1;
        let to = g.node(id).map(present::link_to);
        links = links.child(
            div()
                .id(("design-link", *n))
                .px(px(5.))
                .rounded(px(3.))
                .bg(t.bg_chrome)
                .hover(|s| s.bg(t.bg_hover_row))
                .child(id_label(id.clone(), cx))
                .on_click(cx.listener(move |this, _, w, cx| {
                    if let Some(to) = &to {
                        this.go_to(to, w, cx);
                    }
                })),
        );
    }
    if c.specs.is_empty() && c.rules.is_empty() {
        links = links.child(
            div()
                .text_size(px(12.))
                .text_color(t.text_faint)
                .child("Links to no spec"),
        );
    }
    // DESIGNS-2: the design's issues; clicking one opens Issues at it.
    let mut warns = div().flex().flex_col().gap(px(2.));
    for (ix, message) in &c.issues {
        *n += 1;
        let ix = *ix;
        warns = warns.child(
            div()
                .id(("design-issue", *n))
                .text_size(px(12.))
                .text_color(t.warn)
                .rounded(px(3.))
                .hover(|s| s.bg(t.bg_hover_row))
                .child(format!("⚠ {message}"))
                .on_click(cx.listener(move |this, _, w, cx| {
                    this.issue_filter = None;
                    this.set_view(View::Issues, cx);
                    this.select_issue(ix, w, cx);
                })),
        );
    }
    *n += 1;
    let name = c.name.clone();
    let file = g.node(&c.name).map(|n| n.file.to_string());
    div()
        .id(("design-card", *n))
        .w(px(CARD_W))
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(12.))
        .rounded(px(4.))
        .border_1()
        .border_color(if selected { t.accent } else { t.border })
        .bg(t.bg_panel)
        // DESIGNS-5: click shows it in the Design tab; double-click opens it in the browser.
        .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
            if ev.click_count() >= 2 {
                // PREVIEW-8: double-click keeps opening the browser, on every platform.
                if let Some(f) = &file {
                    this.open_in_browser(f, cx);
                }
            } else {
                this.selected_design = Some(name.clone());
                this.dock_open = true;
                this.dock_tab = DockTab::Panel;
                cx.notify();
            }
        }))
        // DESIGNS-8: the top of the design as Quick Look draws it, or its state names until
        // the picture is made (and always where there is no Quick Look).
        .child(
            div()
                .h(px(PICTURE_H))
                .overflow_hidden()
                .rounded(px(3.))
                .bg(gpui_kit::white())
                .map(|d| match picture {
                    Some(path) => d.child(img(path.clone()).w_full().h(px(CARD_W - 26.))),
                    None => d
                        .bg(t.bg_chrome)
                        .p(px(10.))
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .children(c.states.iter().map(|s| {
                            div()
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(3.))
                                .border_1()
                                .border_color(t.border)
                                .text_size(px(11.))
                                .text_color(t.text_faint)
                                .child(s.to_uppercase())
                        })),
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .child(mono(format!("{}.html", c.name), cx).text_color(t.text))
                .child(div().flex_1())
                .children(
                    c.status
                        .as_ref()
                        .map(|s| Pill::new(s.clone(), present::tone(s))),
                ),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(t.text_muted)
                .child(present::design_summary(c)),
        )
        .child(links)
        .child(warns)
        .into_any_element()
}
