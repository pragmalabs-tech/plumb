//! Intent → plumb-ui: the only place that knows both (architecture §7, RULE-UI-APART).

use plumb_core::model::{NodeData, SpecData, Stage};
use plumb_core::{Graph, Node, NodeKind};
use plumb_ui::{Hue, Tone};

/// A status's pill tone. Statuses a repo adds itself are neutral.
pub fn tone(status: &str) -> Tone {
    match status {
        "idea" => Tone::Idea,
        "agreed" => Tone::Agreed,
        "built" => Tone::Built,
        "live" => Tone::Live,
        _ => Tone::Neutral,
    }
}

/// Who has to do something before a feature moves on (PROJECT-2). In the order the owner looks
/// for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Turn {
    Yours,
    Agents,
    Waiting,
    Done,
}

impl Turn {
    pub const ALL: [Turn; 4] = [Turn::Yours, Turn::Agents, Turn::Waiting, Turn::Done];

    pub fn as_str(self) -> &'static str {
        match self {
            Turn::Yours => "Your turn",
            Turn::Agents => "Agents’ turn",
            Turn::Waiting => "Waiting",
            Turn::Done => "Done",
        }
    }
}

/// `asks` is for an agent that has stopped until the owner says something.
pub fn turn(stage: Stage, asks: bool) -> Turn {
    match stage {
        _ if asks => Turn::Yours,
        Stage::Discussion | Stage::Accept => Turn::Yours,
        Stage::Ready | Stage::Executing | Stage::Checking => Turn::Agents,
        Stage::Idea | Stage::Decided => Turn::Waiting,
        Stage::Done => Turn::Done,
    }
}

pub fn turn_tone(t: Turn) -> Tone {
    match t {
        Turn::Yours => Tone::Call,
        Turn::Agents => Tone::Busy,
        Turn::Waiting => Tone::Rest,
        Turn::Done => Tone::Good,
    }
}

/// Who has what is in a stage, in the words of a column of the board.
pub fn who(s: Stage) -> &'static str {
    match s {
        Stage::Idea => "Nobody yet",
        Stage::Discussion => "You and Shaper",
        Stage::Accept => "You",
        Stage::Decided => "Master holds it",
        Stage::Ready => "Builder can pick it",
        Stage::Executing => "Builder",
        Stage::Checking => "Validator",
        Stage::Done => "Merged",
    }
}

/// The kinds of things in Project, each with its colour.
pub const VISION: Hue = Hue::Grey;
pub const MISSION: Hue = Hue::Purple;
pub const GOAL: Hue = Hue::Blue;
pub const FEATURE: Hue = Hue::Green;

pub fn what(n: &Node) -> Option<&SpecData> {
    match &n.data {
        NodeData::Spec(w) => Some(w),
        _ => None,
    }
}

/// `● built · PR #318`, as in Source inlays.
pub fn status_line(w: &SpecData) -> String {
    if w.evidence.is_empty() {
        format!("● {}", w.status)
    } else {
        format!("● {} · {}", w.status, w.evidence.join(", "))
    }
}

/// The evidence a pill's tooltip shows.
pub fn evidence(w: &SpecData) -> String {
    match (w.evidence.is_empty(), &w.status_since) {
        (true, _) if w.status.as_ref() == "idea" => "No ledger row: an idea.".to_owned(),
        (true, _) => format!("{} with no evidence", w.status),
        (false, Some(since)) => format!("{} since {since} · {}", w.status, w.evidence.join(", ")),
        (false, None) => format!("{} · {}", w.status, w.evidence.join(", ")),
    }
}

/// `file.md:17`.
pub fn place(n: &Node) -> String {
    let name = n.file.rsplit('/').next().unwrap_or(&n.file);
    format!("{name}:{}", n.span.map_or(1, |s| s.line))
}

/// The whats a what clashes with (both directions).
pub fn clashes(g: &Graph, id: &str) -> Vec<String> {
    use plumb_core::EdgeKind;
    let mut out: Vec<String> = g
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::Clashes)
        .filter_map(|e| {
            if &*e.from == id {
                Some(e.to.to_string())
            } else if &*e.to == id {
                Some(e.from.to_string())
            } else {
                None
            }
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// "intent: 4 whys · 4 features · 11 whats · 5 rules".
pub fn summary(g: &Graph) -> String {
    let count = |k: NodeKind| g.nodes.iter().filter(|n| n.kind == k).count();
    let whats = g
        .nodes
        .iter()
        .filter(|n| what(n).is_some_and(|w| !w.retired))
        .count();
    format!(
        "intent: {} goals · {} features · {} specs · {} rules",
        count(NodeKind::Goal),
        count(NodeKind::Feature),
        whats,
        count(NodeKind::Rule)
    )
}

/// Whether a 1-based line is inside a span. A span that ends at column 1 doesn't include
/// that last line: it ends where the next item starts.
pub fn span_has_line(s: &plumb_core::Span, line: u32) -> bool {
    s.line <= line && (line < s.end_line || (line == s.end_line && s.end_col > 1))
}

/// The pill on a decision's title (DECIDE-1): `open`, or `decided` with who and when.
pub fn decision_pill(
    g: &plumb_core::Graph,
    file: &str,
) -> Option<(String, plumb_ui::Tone, String)> {
    let n = g
        .nodes
        .iter()
        .find(|n| *n.file == *file && n.kind == plumb_core::NodeKind::Decision)?;
    let plumb_core::model::NodeData::Decision(d) = &n.data else {
        return None;
    };
    Some(if d.is_open() {
        (
            "open".into(),
            plumb_ui::Tone::Warn,
            "No choice yet: it is listed in Issues until someone chooses.".into(),
        )
    } else {
        let who = d.decided_by.as_deref().unwrap_or("someone");
        let when = d
            .date
            .as_deref()
            .map(|w| format!(" on {w}"))
            .unwrap_or_default();
        (
            "decided".into(),
            plumb_ui::Tone::Built,
            format!("Decided by {who}{when}"),
        )
    })
}

/// Where clicking a node goes: a design, component or doc opens its file; anything else
/// opens where it is defined.
pub fn link_to(n: &Node) -> plumb_core::render::LinkTo {
    use plumb_core::render::LinkTo;
    match n.kind {
        NodeKind::Design | NodeKind::Component | NodeKind::Doc => LinkTo::File {
            path: n.file.to_string(),
            line: 1,
        },
        _ => LinkTo::Node {
            id: n.id.clone(),
            file: n.file.clone(),
            line: n.span.map_or(1, |s| s.line),
        },
    }
}

/// The designs that show a feature: the ones its specs name with `Design:`, and the ones with a
/// state that shows one of its specs (DESK-6). Each with its file.
pub fn designs_of(g: &Graph, feature: &str) -> Vec<(String, String)> {
    use plumb_core::EdgeKind;
    let ours = |id: &str| {
        g.node(id)
            .and_then(what)
            .is_some_and(|w| *w.feature == *feature)
    };
    let designs = g.nodes.iter().filter(|n| n.kind == NodeKind::Design);
    let shown = designs.filter(|n| {
        g.edges.iter().any(|e| match e.kind {
            EdgeKind::Shows => e.from == n.id && ours(&e.to),
            EdgeKind::Design => e.to == n.id && ours(&e.from),
            _ => false,
        })
    });
    shown
        .map(|n| (n.id.to_string(), n.file.to_string()))
        .collect()
}

/// Whether an issue is about a feature: it's in its file, or names it or one of its specs.
pub fn is_about(g: &Graph, i: &plumb_core::Issue, feature: &str) -> bool {
    let file = g.node(feature).map(|n| &n.file);
    file == Some(&i.file)
        || i.ids.iter().any(|id| {
            **id == *feature
                || g.node(id)
                    .and_then(what)
                    .is_some_and(|w| *w.feature == *feature)
        })
}

/// A parsed Mermaid flowchart as plumb-ui diagram data (READ-10).
pub fn diagram(f: &plumb_core::mermaid::Flowchart) -> plumb_ui::Diagram {
    use plumb_core::mermaid::{Direction, Shape, Stroke};
    use plumb_ui::{DiagramEdge, DiagramNode, Flow, Line, NodeShape};
    let nodes = f
        .nodes
        .iter()
        .map(|n| DiagramNode {
            label: n.label.clone().into(),
            shape: match n.shape {
                Shape::Box => NodeShape::Box,
                Shape::Round => NodeShape::Round,
                Shape::Circle => NodeShape::Circle,
                Shape::Diamond => NodeShape::Diamond,
            },
        })
        .collect();
    let edges = f
        .edges
        .iter()
        .map(|e| DiagramEdge {
            from: e.from,
            to: e.to,
            label: e.label.clone().map(Into::into),
            line: match e.stroke {
                Stroke::Solid => Line::Solid,
                Stroke::Dotted => Line::Dotted,
                Stroke::Thick => Line::Thick,
            },
            arrow: e.arrow,
        })
        .collect();
    let flow = match f.direction {
        Direction::Down => Flow::Down,
        Direction::Up => Flow::Up,
        Direction::Right => Flow::Right,
        Direction::Left => Flow::Left,
    };
    plumb_ui::Diagram::new(nodes, edges, flow)
}

/// Why a Mermaid block shows as code (READ-11). `fence_line` is the file line of the
/// opening fence, so a problem's place is a file line.
pub fn mermaid_problem(p: &plumb_core::mermaid::Problem, fence_line: u32) -> String {
    match p.at {
        Some((line, col)) => format!("Line {}, column {col}: {}", fence_line + line, p.message),
        None => p.message.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shopfront_designs_by_feature() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront");
        let ws = plumb_core::Workspace::open(&root).expect("fixture opens");
        let names = |f: &str| -> Vec<String> {
            let all = designs_of(ws.graph(), f);
            all.into_iter().map(|(name, _)| name).collect()
        };
        assert_eq!(names("CHECKOUT"), ["checkout-totals", "coupon-field"]);
        assert_eq!(names("SIGNUP"), ["signup-google"]);
        assert!(names("REFERRAL").is_empty());
    }
}
