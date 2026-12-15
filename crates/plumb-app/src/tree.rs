//! The Tree view (M5): goal → feature → spec, with edges drawn from the parsed graph
//! (TREE-4: nothing is stored, so the lines always match the files).

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use plumb_core::model::Id;
use plumb_core::model::NodeData;
use plumb_core::{EdgeKind, Graph, NodeKind};
use plumb_ui::{Button, Pill, caption, id_label, theme};

use crate::app::{Goto, Plumb, View};
use crate::present;

const PAD: f32 = 24.;
const WHY_X: f32 = PAD;
const WHY_W: f32 = 190.;
const FEATURE_X: f32 = 254.;
const FEATURE_W: f32 = 170.;
const WHAT_X: f32 = 476.;
/// The what column grows with the window, within these bounds.
const WHAT_MIN: f32 = 300.;
const WHAT_MAX: f32 = 560.;
const ROW_H: f32 = 30.;
const ROW_GAP: f32 = 6.;
const FEATURE_GAP: f32 = 14.;
const WHY_GAP: f32 = 30.;
const WHY_H: f32 = 56.;
const FEATURE_H: f32 = 38.;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    fn left(&self) -> (f32, f32) {
        (self.x, self.y + self.h / 2.)
    }
    fn right(&self) -> (f32, f32) {
        (self.x + self.w, self.y + self.h / 2.)
    }
}

/// Where every box goes. Pure, so it can be tested without a window.
#[derive(Debug, Default)]
pub struct Layout {
    pub boxes: Vec<(Id, NodeKind, Rect)>,
    /// From the right side of one box to the left side of another.
    pub edges: Vec<((f32, f32), (f32, f32))>,
    pub height: f32,
    pub what_w: f32,
}

/// `width` is the space the tree has; the what column takes what is left.
pub fn layout(g: &Graph, width: f32) -> Layout {
    let what_w = (width - WHAT_X - PAD).clamp(WHAT_MIN, WHAT_MAX);
    let mut out = Layout {
        what_w,
        ..Layout::default()
    };
    let mut whys: Vec<&Id> = g
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Goal)
        .map(|n| &n.id)
        .collect();
    // The why with the most features first; whys nothing serves yet go last.
    let served = |w: &Id| {
        g.edges
            .iter()
            .filter(|e| e.kind == EdgeKind::Serves && e.to == *w)
            .count()
    };
    whys.sort_by_key(|w| std::cmp::Reverse(served(w)));
    let serves = |f: &Id| -> Vec<Id> {
        g.edges
            .iter()
            .filter(|e| e.kind == EdgeKind::Serves && e.from == *f)
            .map(|e| e.to.clone())
            .collect()
    };
    let features: Vec<(&Id, Vec<Id>)> = g
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Feature)
        .map(|n| (&n.id, serves(&n.id)))
        .collect();
    let whats_of = |f: &Id| -> Vec<&Id> {
        g.nodes
            .iter()
            .filter(|n| matches!(&n.data, NodeData::Spec(w) if w.feature == *f && !w.retired))
            .map(|n| &n.id)
            .collect()
    };

    // Each feature sits under the first why it serves; features serving no why go last.
    let mut groups: Vec<(Option<&Id>, Vec<&Id>)> = whys
        .iter()
        .map(|w| {
            (
                Some(*w),
                features
                    .iter()
                    .filter(|(_, s)| s.first() == Some(*w))
                    .map(|(f, _)| *f)
                    .collect(),
            )
        })
        .collect();
    let orphans: Vec<&Id> = features
        .iter()
        .filter(|(_, s)| s.is_empty() || !s.iter().any(|w| whys.contains(&w)))
        .map(|(f, _)| *f)
        .collect();
    if !orphans.is_empty() {
        groups.push((None, orphans));
    }

    let mut y = PAD;
    let mut rect_of: Vec<(Id, Rect)> = Vec::new();
    for (why, feats) in groups {
        let top = y;
        let mut feat_rects = Vec::new();
        for f in feats {
            let whats = whats_of(f);
            let block_top = y;
            for w in &whats {
                let r = Rect {
                    x: WHAT_X,
                    y,
                    w: what_w,
                    h: ROW_H,
                };
                out.boxes.push(((*w).clone(), NodeKind::Spec, r));
                rect_of.push(((*w).clone(), r));
                y += ROW_H + ROW_GAP;
            }
            let block_h = (y - ROW_GAP - block_top).max(FEATURE_H);
            y = y.max(block_top + FEATURE_H + ROW_GAP);
            let fr = Rect {
                x: FEATURE_X,
                y: block_top + (block_h - FEATURE_H) / 2.,
                w: FEATURE_W,
                h: FEATURE_H,
            };
            out.boxes.push((f.clone(), NodeKind::Feature, fr));
            rect_of.push((f.clone(), fr));
            for w in &whats {
                if let Some((_, wr)) = rect_of.iter().find(|(id, _)| id == *w) {
                    out.edges.push((fr.right(), wr.left()));
                }
            }
            feat_rects.push(fr);
            y += FEATURE_GAP - ROW_GAP;
        }
        let block_h = (y - FEATURE_GAP - top).max(WHY_H);
        y = y.max(top + WHY_H + FEATURE_GAP);
        if let Some(why) = why {
            let r = Rect {
                x: WHY_X,
                y: top + (block_h - WHY_H) / 2.,
                w: WHY_W,
                h: WHY_H,
            };
            out.boxes.push((why.clone(), NodeKind::Goal, r));
            rect_of.push((why.clone(), r));
        }
        y += WHY_GAP - FEATURE_GAP;
    }
    // why → feature edges, including a feature's second and later whys.
    for (f, ws) in &features {
        let Some((_, fr)) = rect_of.iter().find(|(id, _)| id == *f) else {
            continue;
        };
        for w in ws {
            if let Some((_, wr)) = rect_of.iter().find(|(id, _)| id == w) {
                out.edges.push((wr.right(), fr.left()));
            }
        }
    }
    out.height = y + PAD;
    out
}

/// The why's progress line: `now of target`, from its frontmatter.
/// A text line that never wraps: it ends in "…" when the box is too narrow.
fn one_line() -> Div {
    div()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
}

fn goal_line(fields: &std::collections::BTreeMap<String, String>) -> Option<String> {
    let now = fields.get("now");
    let target = fields
        .get("target")
        .map(|t| t.split(" by ").next().unwrap_or(t).to_owned());
    match (now, target) {
        (Some(n), Some(t)) => Some(format!("{n} of {t}")),
        (Some(n), None) => Some(n.clone()),
        (None, Some(t)) => Some(format!("target {t}")),
        (None, None) => None,
    }
}

impl Plumb {
    fn tree_click(&mut self, id: &Id, count: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.selected_node = Some(id.clone());
        self.dock_open = true;
        self.dock_tab = crate::app::DockTab::Panel;
        if count >= 2 {
            let file = self
                .project(cx)
                .and_then(|p| p.ws.graph().node(id))
                .map(|n| n.file.to_string());
            if let Some(file) = file {
                self.set_view(View::Read, cx);
                self.open(&file, Goto::Id(id.clone()), window, cx);
            }
        }
        cx.notify();
    }

    pub fn render_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx).clone();
        let Some(p) = self.project(cx) else {
            return div().into_any_element();
        };
        let g = p.ws.graph();
        let dock = if self.dock_open {
            self.dock_w(window)
        } else {
            0.
        };
        let width = f32::from(window.viewport_size().width) - crate::shell::PROJECT_PANEL_W - dock;
        let lay = layout(g, width);
        if std::mem::take(&mut self.tree_reveal)
            && let Some(sel) = &self.selected_node
            && let Some((_, _, r)) = lay.boxes.iter().find(|(id, _, _)| id == sel)
        {
            // Leave a little room above, so the node isn't flush with the header.
            let y = (r.y - 80.).max(0.);
            self.tree_scroll.set_offset(point(px(0.), px(-y)));
        }
        let clashing: Vec<&Id> = g
            .edges
            .iter()
            .filter(|e| e.kind == EdgeKind::Clashes)
            .flat_map(|e| [&e.from, &e.to])
            .collect();
        let selected = self.selected_node.clone();
        let this = cx.entity().downgrade();
        let count = |k: NodeKind| g.nodes.iter().filter(|n| n.kind == k).count();
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(32.))
            .px(px(16.))
            .border_b_1()
            .border_color(t.border)
            .child(caption("GOAL → FEATURE → SPEC", cx))
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(t.text_muted)
                    .child(format!(
                        "{} goals · {} features · {} specs",
                        count(NodeKind::Goal),
                        count(NodeKind::Feature),
                        g.nodes
                            .iter()
                            .filter_map(present::what)
                            .filter(|w| !w.retired)
                            .count()
                    )),
            );

        let mut canvas_box = div()
            .relative()
            .w(px(WHAT_X + lay.what_w + PAD))
            .h(px(lay.height));
        let edges = lay.edges.clone();
        let edge_color = t.border_strong;
        canvas_box = canvas_box.child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let o = bounds.origin;
                    for ((x1, y1), (x2, y2)) in &edges {
                        let a = point(o.x + px(*x1), o.y + px(*y1));
                        let b = point(o.x + px(*x2), o.y + px(*y2));
                        let mid = (x2 - x1) / 2.;
                        let mut path = PathBuilder::stroke(px(1.));
                        path.move_to(a);
                        path.cubic_bezier_to(
                            b,
                            point(a.x + px(mid), a.y),
                            point(b.x - px(mid), b.y),
                        );
                        if let Ok(path) = path.build() {
                            window.paint_path(path, edge_color);
                        }
                    }
                },
            )
            .absolute()
            .size_full(),
        );

        for (i, (id, kind, r)) in lay.boxes.iter().enumerate() {
            let Some(n) = g.node(id) else { continue };
            let is_sel = selected.as_deref() == Some(&**id);
            let clash = clashing.contains(&id);
            let w = this.clone();
            let id2 = id.clone();
            let base = div()
                .id(("tree-node", i))
                .absolute()
                .left(px(r.x))
                .top(px(r.y))
                .w(px(r.w))
                .h(px(r.h))
                .rounded(px(5.))
                .border_1()
                .cursor_pointer()
                .overflow_hidden()
                .on_click(move |ev, win, cx| {
                    let _ = w.update(cx, |this, cx| {
                        this.tree_click(&id2, ev.click_count(), win, cx)
                    });
                })
                .on_mouse_down(MouseButton::Right, {
                    let w = this.clone();
                    let id = id.clone();
                    let place = format!("{}:{}", n.file, n.span.map_or(1, |s| s.line));
                    move |ev, win, cx| {
                        cx.stop_propagation();
                        let _ = w.update(cx, |this, cx| {
                            this.selected_node = Some(id.clone());
                            this.show_menu(
                                ev.position,
                                crate::menus::for_node(&id, &place),
                                win,
                                cx,
                            )
                        });
                    }
                });
            let title = n.title.clone().unwrap_or_else(|| n.id.to_string());
            let el = match kind {
                NodeKind::Goal => {
                    let line = match &n.data {
                        NodeData::Goal(d) => goal_line(&d.fields),
                        _ => None,
                    };
                    let tip = match &line {
                        Some(l) => format!("{title}\n{l}"),
                        None => title.clone(),
                    };
                    // TREE-5: one line each, ending in "…", so nothing is cut at the top or bottom.
                    base.tooltip(plumb_ui::tip(tip))
                        .px(px(12.))
                        .flex()
                        .flex_col()
                        .justify_center()
                        .bg(t.bg_chrome)
                        .border_color(if is_sel {
                            t.accent
                        } else {
                            t.accent.opacity(0.45)
                        })
                        .child(
                            one_line()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text)
                                .child(title),
                        )
                        .when_some(line, |d, l| {
                            d.child(one_line().text_size(px(12.)).text_color(t.link).child(l))
                        })
                }
                NodeKind::Feature => base
                    .tooltip(plumb_ui::tip(title.clone()))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .bg(t.bg_panel)
                    .border_color(if is_sel { t.accent } else { t.border })
                    .text_size(px(13.))
                    .text_color(t.text)
                    .child(one_line().child(title)),
                _ => {
                    let w = present::what(n);
                    let text = w.map(|w| w.text.clone()).unwrap_or_default();
                    let status = w.map(|w| w.status.to_string());
                    base.tooltip(plumb_ui::tip(text.clone()))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .bg(t.bg_panel)
                        .border_color(if is_sel {
                            t.accent
                        } else if clash {
                            t.warn
                        } else {
                            t.border
                        })
                        .child(
                            div()
                                .flex_none()
                                .w(px(92.))
                                .child(id_label(n.id.to_string(), cx)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .text_color(t.text)
                                .child(text.clone()),
                        )
                        .when_some(status, |d, s| {
                            d.child(Pill::new(s.clone(), present::tone(&s)))
                        })
                }
            };
            canvas_box = canvas_box.child(el);
        }

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(t.bg_editor)
            .child(header)
            .child(
                div()
                    .id("tree-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_scroll()
                    .track_scroll(&self.tree_scroll)
                    .child(canvas_box)
                    .child(
                        div()
                            .px(px(PAD))
                            .pb(px(PAD))
                            .text_size(px(12.))
                            .text_color(t.text_muted)
                            .child("Lines come from goals: in each feature's frontmatter and from the file each spec is in. Orange border: a clash."),
                    ),
            )
            .into_any_element()
    }

    /// The dock's Selected tab: what the clicked node is, from the parsed graph.
    pub fn render_selected_panel(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let Some(p) = self.project(cx) else {
            return div().into_any_element();
        };
        let g = p.ws.graph();
        let Some(n) = self.selected_node.as_deref().and_then(|id| g.node(id)) else {
            return div()
                .p(px(12.))
                .text_color(t.text_muted)
                .child("Click a node to see it here. Double-click opens it.")
                .into_any_element();
        };
        let mut rows: Vec<(String, String)> = Vec::new();
        let whats_of = |f: &Id| {
            g.nodes
                .iter()
                .filter_map(present::what)
                .filter(|w| w.feature == *f && !w.retired)
                .collect::<Vec<_>>()
        };
        let live = |ws: &[&plumb_core::model::SpecData]| {
            ws.iter().filter(|w| w.status.as_ref() == "live").count()
        };
        match &n.data {
            NodeData::Goal(d) => {
                for (k, v) in &d.fields {
                    if k != "owner" {
                        let mut k = k.clone();
                        if let Some(c) = k.get(..1) {
                            k = c.to_uppercase() + k.get(1..).unwrap_or("");
                        }
                        rows.push((k, v.clone()));
                    }
                }
                let feats: Vec<&Id> = g
                    .edges
                    .iter()
                    .filter(|e| e.kind == EdgeKind::Serves && e.to == n.id)
                    .map(|e| &e.from)
                    .collect();
                let whats: Vec<_> = feats.iter().flat_map(|f| whats_of(f)).collect();
                rows.push(("Features".into(), feats.len().to_string()));
                rows.push((
                    "Specs".into(),
                    format!("{} · {} live", whats.len(), live(&whats)),
                ));
            }
            NodeData::Feature(d) => {
                rows.push((
                    "Serves".into(),
                    if d.goals.is_empty() {
                        "—".into()
                    } else {
                        d.goals
                            .iter()
                            .map(|w| w.to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    },
                ));
                if let Some(j) = &d.journey {
                    rows.push(("Journey".into(), j.to_string()));
                }
                if let Some(m) = &d.milestone {
                    rows.push(("Milestone".into(), m.clone()));
                }
                let whats = whats_of(&n.id);
                rows.push((
                    "Specs".into(),
                    format!("{} · {} live", whats.len(), live(&whats)),
                ));
            }
            NodeData::Spec(w) => {
                rows.push(("Feature".into(), w.feature.to_string()));
                rows.push((
                    "Done when".into(),
                    w.done_when.clone().unwrap_or_else(|| "—".into()),
                ));
                for c in &w.checks {
                    rows.push(("Checked by".into(), c.to_string()));
                }
                rows.push(("Status".into(), present::evidence(w)));
                let c = present::clashes(g, &n.id);
                if !c.is_empty() {
                    rows.push(("Clashes".into(), c.join(", ")));
                }
            }
            _ => {}
        }
        let title = match &n.data {
            NodeData::Spec(w) => w.text.clone(),
            _ => n.title.clone().unwrap_or_else(|| n.id.to_string()),
        };
        let path = n.file.strip_prefix("intent/").unwrap_or(&n.file).to_owned();
        // IDEAS-3: on a goal, ask Claude what to do next.
        let ideas = (n.kind == NodeKind::Goal).then(|| {
            let goal = n.id.to_string();
            div()
                .pt(px(8.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    Button::new("ask-ideas", "Ask Claude for ideas")
                        .on_click(cx.listener(move |this, _, w, cx| this.ask_for_ideas(&goal, w, cx))),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(t.text_faint)
                        .child(format!(
                            "Runs claude on {} with this goal's brief. It proposes up to three specs and edits only intent/.",
                            crate::issues::ideas_branch(&n.id)
                        )),
                )
        });
        div()
            .id("selected-panel")
            .flex_1()
            .overflow_y_scroll()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.text)
                    .child(title),
            )
            .child(
                div()
                    .font_family(t.mono_font.clone())
                    .text_size(px(12.))
                    .text_color(t.text_muted)
                    .child(format!("{path}:{}", n.span.map_or(1, |s| s.line))),
            )
            .children(rows.into_iter().map(|(k, v)| {
                div()
                    .flex()
                    .gap(px(12.))
                    .text_size(px(13.))
                    .child(
                        div()
                            .w(px(110.))
                            .flex_none()
                            .text_color(t.text_muted)
                            .child(k),
                    )
                    .child(div().flex_1().min_w_0().text_color(t.text).child(v))
            }))
            .when_some(n.summary.clone(), |d, s| {
                d.child(
                    div()
                        .pt(px(6.))
                        .text_size(px(13.))
                        .text_color(t.text_muted)
                        .child(s),
                )
            })
            .children(ideas)
            .into_any_element()
    }

    /// IDEAS-3: a terminal tab on `intent/ideas-<goal>` running claude with the goal's prompt.
    pub fn ask_for_ideas(&mut self, goal: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = self
            .project(cx)
            .and_then(|p| plumb_core::brief::prompt(&p.ws, goal))
        else {
            return;
        };
        let cmd = crate::issues::ideas_command(&crate::issues::ideas_branch(goal), &prompt);
        if let Some(term) = self.add_terminal(None, window, cx) {
            term.update(cx, |t, _| t.write(&cmd));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NodeKind, layout};

    #[test]
    fn shopfront_tree_has_every_why_feature_and_active_what() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront");
        let ws = plumb_core::Workspace::open(&root).expect("open shopfront");
        let lay = layout(ws.graph(), 900.);
        let n = |k: NodeKind| lay.boxes.iter().filter(|(_, kind, _)| *kind == k).count();
        assert_eq!(n(NodeKind::Goal), 4);
        assert_eq!(n(NodeKind::Feature), 4);
        assert!(n(NodeKind::Spec) >= 10);
        // Every feature has one line per why it serves, and one per what.
        assert!(lay.edges.len() >= n(NodeKind::Spec) + 4);
        // No two boxes in a column overlap.
        for (i, (_, ka, a)) in lay.boxes.iter().enumerate() {
            for (_, kb, b) in lay.boxes.iter().skip(i + 1) {
                if ka == kb {
                    assert!(a.y + a.h <= b.y || b.y + b.h <= a.y, "{a:?} overlaps {b:?}");
                }
            }
        }
    }
}
