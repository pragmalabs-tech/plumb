//! Intent → plumb-ui: the only place that knows both (architecture §7, RULE-UI-APART).

use plumb_core::model::{NodeData, SpecData};
use plumb_core::{Graph, Node, NodeKind};
use plumb_ui::Tone;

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
