//! A small flowchart drawing: boxes in layers, arrows between them (READ-10). It takes plain
//! nodes and edges; the app maps Mermaid into them.
//!
//! Layout: each node's layer is its longest path from a source (edges that close a cycle
//! are ignored for this); nodes in a layer are ordered by first appearance, then by a few
//! passes of the average position of their neighbours in the layer before, which keeps
//! most arrows from crossing.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, IntoElement, ParentElement, PathBuilder, Pixels, RenderOnce, SharedString, Styled, Window,
    canvas, div, point, px,
};

use crate::theme::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Down,
    Up,
    Right,
    Left,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeShape {
    Box,
    Round,
    Circle,
    Diamond,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Solid,
    Dotted,
    Thick,
}

#[derive(Clone, Debug)]
pub struct DiagramNode {
    pub label: SharedString,
    pub shape: NodeShape,
}

#[derive(Clone, Debug)]
pub struct DiagramEdge {
    pub from: usize,
    pub to: usize,
    pub label: Option<SharedString>,
    pub line: Line,
    pub arrow: bool,
}

/// A placed box: x, y, width, height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub boxes: Vec<Rect>,
    pub width: f32,
    pub height: f32,
}

const CHAR_W: f32 = 7.2;
const NODE_H: f32 = 34.;
const PAD_X: f32 = 14.;
const GAP_IN_LAYER: f32 = 24.;
const GAP_LAYERS: f32 = 56.;
const MARGIN: f32 = 12.;

fn node_size(n: &DiagramNode) -> (f32, f32) {
    let text = n.label.chars().count() as f32 * CHAR_W;
    match n.shape {
        NodeShape::Diamond => (text + 4. * PAD_X, NODE_H + 18.),
        NodeShape::Circle => {
            let d = (text + 2. * PAD_X).max(NODE_H + 10.);
            (d, d)
        }
        _ => ((text + 2. * PAD_X).max(60.), NODE_H),
    }
}

/// The layer of each node.
fn layers(n: usize, edges: &[DiagramEdge]) -> Vec<usize> {
    // Drop edges that close a cycle: depth-first, an edge back to a node on the stack.
    let mut state = vec![0u8; n]; // 0 new, 1 on stack, 2 done
    let mut forward: Vec<(usize, usize)> = vec![];
    let mut out: Vec<Vec<usize>> = vec![vec![]; n];
    for e in edges {
        if e.to < n
            && e.from != e.to
            && let Some(o) = out.get_mut(e.from)
        {
            o.push(e.to);
        }
    }
    for root in 0..n {
        if state.get(root) != Some(&0) {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = vec![(root, 0)];
        if let Some(s) = state.get_mut(root) {
            *s = 1;
        }
        while let Some(&mut (v, ref mut k)) = stack.last_mut() {
            let next = out.get(v).and_then(|o| o.get(*k)).copied();
            *k += 1;
            match next {
                Some(w) => match state.get(w).copied() {
                    Some(0) => {
                        forward.push((v, w));
                        if let Some(s) = state.get_mut(w) {
                            *s = 1;
                        }
                        stack.push((w, 0));
                    }
                    Some(2) => forward.push((v, w)),
                    _ => {} // back edge: ignored for layering
                },
                None => {
                    if let Some(s) = state.get_mut(v) {
                        *s = 2;
                    }
                    stack.pop();
                }
            }
        }
    }
    // Longest path over the forward edges (a DAG), by relaxing n times at most.
    let mut layer = vec![0usize; n];
    for _ in 0..n {
        let mut changed = false;
        for &(a, b) in &forward {
            let la = layer.get(a).copied().unwrap_or(0);
            if let Some(lb) = layer.get_mut(b)
                && *lb < la + 1
            {
                *lb = la + 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    layer
}

pub fn layout(nodes: &[DiagramNode], edges: &[DiagramEdge], flow: Flow) -> Layout {
    let n = nodes.len();
    let layer = layers(n, edges);
    let count = layer.iter().max().map_or(0, |m| m + 1);
    let mut rows: Vec<Vec<usize>> = vec![vec![]; count];
    for (v, &l) in layer.iter().enumerate() {
        if let Some(r) = rows.get_mut(l) {
            r.push(v);
        }
    }
    // Order each layer by the average position of its parents in the layer before.
    for _ in 0..4 {
        for l in 1..count {
            let prev: Vec<usize> = rows.get(l - 1).cloned().unwrap_or_default();
            let pos = |v: usize| prev.iter().position(|&p| p == v);
            if let Some(row) = rows.get_mut(l) {
                let key = |v: usize| {
                    let ps: Vec<f32> = edges
                        .iter()
                        .filter(|e| e.to == v)
                        .filter_map(|e| pos(e.from).map(|p| p as f32))
                        .collect();
                    if ps.is_empty() {
                        f32::MAX
                    } else {
                        ps.iter().sum::<f32>() / ps.len() as f32
                    }
                };
                let mut keyed: Vec<(f32, usize, usize)> = row
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| (key(v), i, v))
                    .collect();
                keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                *row = keyed.into_iter().map(|k| k.2).collect();
            }
        }
    }
    let sizes: Vec<(f32, f32)> = nodes.iter().map(node_size).collect();
    let size = |v: usize| sizes.get(v).copied().unwrap_or((60., NODE_H));
    let across = matches!(flow, Flow::Right | Flow::Left);
    // Along the flow: each layer is as deep as its deepest node. Across: nodes side by side.
    let depth = |v: usize| if across { size(v).0 } else { size(v).1 };
    let breadth = |v: usize| if across { size(v).1 } else { size(v).0 };
    let layer_depth: Vec<f32> = rows
        .iter()
        .map(|r| r.iter().map(|&v| depth(v)).fold(0., f32::max))
        .collect();
    let row_breadth: Vec<f32> = rows
        .iter()
        .map(|r| {
            r.iter().map(|&v| breadth(v)).sum::<f32>()
                + GAP_IN_LAYER * r.len().saturating_sub(1) as f32
        })
        .collect();
    let max_breadth = row_breadth.iter().copied().fold(0., f32::max);
    let total_depth = layer_depth.iter().sum::<f32>() + GAP_LAYERS * count.saturating_sub(1) as f32;
    let mut boxes = vec![
        Rect {
            x: 0.,
            y: 0.,
            w: 0.,
            h: 0.
        };
        n
    ];
    let mut along = 0.;
    for (l, row) in rows.iter().enumerate() {
        let d = layer_depth.get(l).copied().unwrap_or(0.);
        let mut side = (max_breadth - row_breadth.get(l).copied().unwrap_or(0.)) / 2.;
        for &v in row {
            let (w, h) = size(v);
            let b = breadth(v);
            // Centre the node within its layer's depth.
            let a = along + (d - depth(v)) / 2.;
            let (a, s) = match flow {
                Flow::Down | Flow::Right => (a, side),
                Flow::Up | Flow::Left => (total_depth - a - depth(v), side),
            };
            let (x, y) = if across { (a, s) } else { (s, a) };
            if let Some(r) = boxes.get_mut(v) {
                *r = Rect {
                    x: x + MARGIN,
                    y: y + MARGIN,
                    w,
                    h,
                };
            }
            side += b + GAP_IN_LAYER;
        }
        along += d + GAP_LAYERS;
    }
    let (w, h) = if across {
        (total_depth, max_breadth)
    } else {
        (max_breadth, total_depth)
    };
    // Loops swing out past the boxes: leave them room.
    let loops = edges.iter().any(|e| {
        e.from != e.to
            && matches!((boxes.get(e.from), boxes.get(e.to)), (Some(a), Some(b)) if is_back(*a, *b, flow))
    });
    // A loop may swing out on either side: shift the boxes and widen the drawing by as
    // much on both sides.
    let room = if loops { LOOP + 8. } else { 0. };
    for r in &mut boxes {
        if across {
            r.y += room;
        } else {
            r.x += room;
        }
    }
    let (extra_w, extra_h) = if across {
        (0., 2. * room)
    } else {
        (2. * room, 0.)
    };
    Layout {
        boxes,
        width: w + 2. * MARGIN + extra_w,
        height: h + 2. * MARGIN + extra_h,
    }
}

/// How far a loop (an edge against the flow) swings out past the boxes it joins.
const LOOP: f32 = 44.;

/// Whether the edge from `a` to `b` goes against the flow, or stays in one layer.
fn is_back(a: Rect, b: Rect, flow: Flow) -> bool {
    match flow {
        Flow::Down => b.y <= a.y,
        Flow::Up => b.y >= a.y,
        Flow::Right => b.x <= a.x,
        Flow::Left => b.x >= a.x,
    }
}

/// An edge's start, end, and the two control points of its curve.
type Curve = ((f32, f32), (f32, f32), (f32, f32), (f32, f32));

/// The span of all boxes across the flow: (min x, max x) for a vertical flow, (min y,
/// max y) for a horizontal one. Loops swing outside it.
fn span(boxes: &[Rect], flow: Flow) -> (f32, f32) {
    let across = |r: &Rect| match flow {
        Flow::Down | Flow::Up => (r.x, r.x + r.w),
        Flow::Right | Flow::Left => (r.y, r.y + r.h),
    };
    boxes
        .iter()
        .map(across)
        .fold((f32::MAX, f32::MIN), |(lo, hi), (a, b)| {
            (lo.min(a), hi.max(b))
        })
}

/// The curve for an edge. Along the flow it leaves the middle of `a`'s far side and enters
/// the middle of `b`'s near side. A loop (against the flow) leaves on the side of the
/// diagram `a` is nearer to, and swings outside every box before entering `b` on that side.
fn curve(a: Rect, b: Rect, flow: Flow, (lo, hi): (f32, f32)) -> Curve {
    let cy = |r: Rect| r.y + r.h / 2.;
    let cx = |r: Rect| r.x + r.w / 2.;
    if is_back(a, b, flow) {
        let mid = (lo + hi) / 2.;
        return match flow {
            Flow::Down | Flow::Up => {
                let right = cx(a) >= mid;
                let side = |r: Rect| if right { r.x + r.w } else { r.x };
                let (p, q) = ((side(a), cy(a)), (side(b), cy(b)));
                let out = if right { hi + LOOP } else { lo - LOOP };
                (p, q, (out, p.1), (out, q.1))
            }
            Flow::Right | Flow::Left => {
                let below = cy(a) >= mid;
                let side = |r: Rect| if below { r.y + r.h } else { r.y };
                let (p, q) = ((cx(a), side(a)), (cx(b), side(b)));
                let out = if below { hi + LOOP } else { lo - LOOP };
                (p, q, (p.0, out), (q.0, out))
            }
        };
    }
    let (p, q) = ends(a, b, flow);
    let (c1, c2) = match flow {
        Flow::Down | Flow::Up => {
            let m = (p.1 + q.1) / 2.;
            ((p.0, m), (q.0, m))
        }
        Flow::Right | Flow::Left => {
            let m = (p.0 + q.0) / 2.;
            ((m, p.1), (m, q.1))
        }
    };
    (p, q, c1, c2)
}

/// Where an edge along the flow leaves `a` and enters `b`: the middles of the facing sides.
fn ends(a: Rect, b: Rect, flow: Flow) -> ((f32, f32), (f32, f32)) {
    let cx = |r: Rect| r.x + r.w / 2.;
    let cy = |r: Rect| r.y + r.h / 2.;
    match flow {
        Flow::Down => ((cx(a), a.y + a.h), (cx(b), b.y)),
        Flow::Up => ((cx(a), a.y), (cx(b), b.y + b.h)),
        Flow::Right => ((a.x + a.w, cy(a)), (b.x, cy(b))),
        Flow::Left => ((a.x, cy(a)), (b.x + b.w, cy(b))),
    }
}

#[derive(IntoElement)]
pub struct Diagram {
    nodes: Vec<DiagramNode>,
    edges: Vec<DiagramEdge>,
    flow: Flow,
}

impl Diagram {
    pub fn new(nodes: Vec<DiagramNode>, edges: Vec<DiagramEdge>, flow: Flow) -> Self {
        Diagram { nodes, edges, flow }
    }
}

impl RenderOnce for Diagram {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx).clone();
        let lay = layout(&self.nodes, &self.edges, self.flow);
        let flow = self.flow;
        let lines: Vec<(Rect, Rect, Line, bool)> = self
            .edges
            .iter()
            .filter(|e| e.from != e.to)
            .filter_map(|e| {
                Some((
                    *lay.boxes.get(e.from)?,
                    *lay.boxes.get(e.to)?,
                    e.line,
                    e.arrow,
                ))
            })
            .collect();
        let color = t.text_muted;
        let box_span = span(&lay.boxes, flow);
        let diamonds: Vec<Rect> = self
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.shape == NodeShape::Diamond)
            .filter_map(|(i, _)| lay.boxes.get(i).copied())
            .collect();
        let (fill, edge) = (t.bg_panel, t.border_strong);
        let mut root = div().relative().w(px(lay.width)).h(px(lay.height)).child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let o = bounds.origin;
                    let at = |(x, y): (f32, f32)| point(o.x + px(x), o.y + px(y));
                    for r in &diamonds {
                        let pts = [
                            (r.x + r.w / 2., r.y),
                            (r.x + r.w, r.y + r.h / 2.),
                            (r.x + r.w / 2., r.y + r.h),
                            (r.x, r.y + r.h / 2.),
                        ];
                        for stroke in [false, true] {
                            let mut d = if stroke {
                                PathBuilder::stroke(px(1.))
                            } else {
                                PathBuilder::fill()
                            };
                            d.move_to(at(pts[0]));
                            for p in &pts[1..] {
                                d.line_to(at(*p));
                            }
                            d.close();
                            if let Ok(d) = d.build() {
                                window.paint_path(d, if stroke { edge } else { fill });
                            }
                        }
                    }
                    for &(a, b, line, arrow) in &lines {
                        let (p, q, c1, c2) = curve(a, b, flow, box_span);
                        let width: Pixels = px(if line == Line::Thick { 2. } else { 1. });
                        let mut path = PathBuilder::stroke(width);
                        if line == Line::Dotted {
                            path = path.dash_array(&[px(3.), px(3.)]);
                        }
                        path.move_to(at(p));
                        path.cubic_bezier_to(at(q), at(c1), at(c2));
                        if let Ok(path) = path.build() {
                            window.paint_path(path, color);
                        }
                        if arrow {
                            // A small filled triangle, pointing the way the curve
                            // arrives: from its last control point into the box.
                            let (dx, dy) = {
                                let (x, y) = (q.0 - c2.0, q.1 - c2.1);
                                let len = (x * x + y * y).sqrt().max(0.001);
                                (x / len, y / len)
                            };
                            let (tip_x, tip_y) = q;
                            let base = (tip_x - dx * 7., tip_y - dy * 7.);
                            let side = (-dy * 4., dx * 4.);
                            let mut head = PathBuilder::fill();
                            head.move_to(at(q));
                            head.line_to(at((base.0 + side.0, base.1 + side.1)));
                            head.line_to(at((base.0 - side.0, base.1 - side.1)));
                            head.close();
                            if let Ok(head) = head.build() {
                                window.paint_path(head, color);
                            }
                        }
                    }
                },
            )
            .absolute()
            .size_full(),
        );
        for (i, n) in self.nodes.iter().enumerate() {
            let Some(r) = lay.boxes.get(i).copied() else {
                continue;
            };
            let radius = match n.shape {
                NodeShape::Box => 3.,
                NodeShape::Round => r.h / 2.,
                NodeShape::Circle => r.w / 2.,
                NodeShape::Diamond => 3.,
            };
            let diamond = n.shape == NodeShape::Diamond;
            let b = div()
                .absolute()
                .left(px(r.x))
                .top(px(r.y))
                .w(px(r.w))
                .h(px(r.h))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius))
                .when(!diamond, |b| {
                    b.border_1().border_color(t.border_strong).bg(t.bg_panel)
                })
                .text_size(px(12.))
                .text_color(t.text)
                .child(n.label.clone());
            // A diamond's outline is painted on the canvas: GPUI can't rotate a box.
            root = root.child(b);
        }
        for e in &self.edges {
            let (Some(label), Some(a), Some(b)) =
                (&e.label, lay.boxes.get(e.from), lay.boxes.get(e.to))
            else {
                continue;
            };
            // The curve's middle: a cubic Bézier at t = ½.
            let (p, q, c1, c2) = curve(*a, *b, flow, span(&lay.boxes, flow));
            let mx = (p.0 + 3. * c1.0 + 3. * c2.0 + q.0) / 8.;
            let my = (p.1 + 3. * c1.1 + 3. * c2.1 + q.1) / 8.;
            let w = label.chars().count() as f32 * 6.4 + 8.;
            root = root.child(
                div()
                    .absolute()
                    .left(px(mx - w / 2.))
                    .top(px(my - 8.))
                    .w(px(w))
                    .h(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(2.))
                    .bg(t.bg_chrome)
                    .text_size(px(11.))
                    .text_color(t.text_muted)
                    .child(label.clone()),
            );
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(label: &str) -> DiagramNode {
        DiagramNode {
            label: label.to_owned().into(),
            shape: NodeShape::Box,
        }
    }

    fn e(from: usize, to: usize) -> DiagramEdge {
        DiagramEdge {
            from,
            to,
            label: None,
            line: Line::Solid,
            arrow: true,
        }
    }

    #[test]
    fn crate_diagram_left_to_right() {
        // cli → core, app → core, app → ui, app → term
        let nodes = [
            "plumb-cli",
            "plumb-core",
            "plumb-app",
            "plumb-ui",
            "plumb-term",
        ]
        .map(n);
        let edges = [e(0, 1), e(2, 1), e(2, 3), e(2, 4)];
        let lay = layout(&nodes, &edges, Flow::Right);
        // Nodes are centred in their column.
        let x = |i: usize| lay.boxes[i].x + lay.boxes[i].w / 2.;
        // Sources in the first column, everything they point at in the second.
        assert_eq!(x(0), x(2));
        assert!(x(1) > x(0) && x(3) > x(0) && x(4) > x(0));
        assert_eq!(x(1), x(3));
        assert_eq!(x(1), x(4));
        // No two boxes overlap.
        for i in 0..5 {
            for j in i + 1..5 {
                let (a, b) = (lay.boxes[i], lay.boxes[j]);
                let apart =
                    a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{i} and {j} overlap");
            }
        }
    }

    #[test]
    fn cycles_and_bad_indexes_do_not_hang_or_panic() {
        let nodes = ["a", "b", "c"].map(n);
        let edges = [e(0, 1), e(1, 2), e(2, 0), e(1, 1), e(7, 0)];
        let lay = layout(&nodes, &edges, Flow::Down);
        assert!(lay.boxes[0].y < lay.boxes[1].y && lay.boxes[1].y < lay.boxes[2].y);
        let empty = layout(&[], &[], Flow::Up);
        assert!(empty.boxes.is_empty());
    }
}
