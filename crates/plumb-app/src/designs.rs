//! The Designs view (M13): every design in the repo as a card, with its states and the
//! specs and rules it links to (DESIGNS-1).

use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::*;
use plumb_core::NodeKind;
use plumb_ui::{Pill, caption, id_label, mono, theme};

use crate::app::{Plumb, View};
use crate::present;

const CARD_W: f32 = 300.;

impl Plumb {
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
                    .filter_map(|&i| Some(design_card(cards.get(i)?, g, &mut n, cx)))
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
        if cards.is_empty() {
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

    pub fn render_design_panel(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        div()
            .p(px(12.))
            .text_color(theme(cx).text_muted)
            .child("Each card shows a design's states and the specs and rules it links to. Click an ID to open it.")
            .into_any_element()
    }
}

/// One design's card: name, summary, its specs and rules as links, and its issues
/// (DESIGNS-1, DESIGNS-2). `n` numbers the clickable parts so their ids stay unique.
fn design_card(
    c: &present::DesignCard,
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
    div()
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
