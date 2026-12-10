//! The Designs view (M13): every design in the repo as a card, with its states and the
//! specs and rules it links to (DESIGNS-1).

use gpui_kit::*;
use plumb_core::NodeKind;
use plumb_ui::{caption, id_label, mono, theme};

use crate::app::Plumb;
use crate::present;

const CARD_W: f32 = 300.;

impl Plumb {
    pub fn render_designs(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let Some(p) = self.project(cx) else {
            return div().into_any_element();
        };
        let g = p.ws.graph();
        let cards = present::design_cards(g);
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
                div()
                    .text_size(px(12.))
                    .text_color(t.text_muted)
                    .child(format!("{} designs · {components} components", cards.len())),
            );

        let mut n = 0usize;
        let mut els: Vec<AnyElement> = vec![];
        for c in &cards {
            let mut links = div().flex().flex_wrap().gap(px(6.));
            for id in c.specs.iter().chain(&c.rules) {
                n += 1;
                let to = g.node(id).map(present::link_to);
                links = links.child(
                    div()
                        .id(("design-link", n))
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
            els.push(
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
                    .child(mono(format!("{}.html", c.name), cx).text_color(t.text))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(t.text_muted)
                            .child(present::design_summary(c)),
                    )
                    .child(links)
                    .into_any_element(),
            );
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
                    .child(div().flex().flex_wrap().gap(px(12.)).children(els)),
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
