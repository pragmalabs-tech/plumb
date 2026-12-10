//! One page about a goal (IDEAS-1): where it stands, what is planned toward it, and what is
//! wrong. The same text for the command line and the app, so a person and Claude read the
//! same picture.

use std::fmt::Write as _;

use crate::Workspace;
use crate::model::{Issue, Node, NodeData, NodeKind, Severity};

/// The brief for `goal`, or `None` when no goal has that ID.
pub fn brief(ws: &Workspace, goal: &str) -> Option<String> {
    let g = ws.graph();
    let node = g.node(goal).filter(|n| n.kind == NodeKind::Goal)?;
    let NodeData::Goal(data) = &node.data else {
        return None;
    };
    let field = |k: &str| {
        data.fields
            .get(k)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
    };

    let mut out = String::new();
    let title = node.title.as_deref().unwrap_or(goal);
    let _ = writeln!(out, "{goal} · {title}");
    let metric = field("metric").unwrap_or("no metric");
    let now = field("now").unwrap_or("now not set");
    let target = field("target").unwrap_or("no target");
    let _ = writeln!(out, "{metric} · {now} → {target}");
    let _ = writeln!(out, "{}", node.file);
    if let Some(s) = &node.summary {
        let _ = writeln!(out, "\n{s}");
    }

    let features: Vec<&Node> = g
        .nodes
        .iter()
        .filter(|n| matches!(&n.data, NodeData::Feature(f) if f.goals.iter().any(|x| **x == *goal)))
        .collect();
    let order = ws.status_order();
    let mut ids: Vec<&str> = vec![goal];
    let mut files: Vec<&str> = vec![&node.file];

    if features.is_empty() {
        let _ = writeln!(out, "\nNo feature lists {goal} in its goals.");
    }
    for f in &features {
        ids.push(&f.id);
        files.push(&f.file);
        let specs: Vec<(&Node, &crate::model::SpecData)> = g
            .nodes
            .iter()
            .filter_map(|n| match &n.data {
                NodeData::Spec(s) if s.feature == f.id && !s.retired => Some((n, s)),
                _ => None,
            })
            .collect();
        ids.extend(specs.iter().map(|(n, _)| &*n.id));
        let counts: Vec<String> = order
            .iter()
            .filter_map(|st| {
                let k = specs.iter().filter(|(_, s)| *s.status == **st).count();
                (k > 0).then(|| format!("{k} {st}"))
            })
            .collect();
        let plural = if specs.len() == 1 { "" } else { "s" };
        let ftitle = f.title.as_deref().unwrap_or(&f.id);
        let _ = writeln!(out, "\n{ftitle} ({}) · {}", f.id, f.file);
        let _ = writeln!(
            out,
            "  {} spec{plural}{}{}",
            specs.len(),
            if counts.is_empty() { "" } else { ": " },
            counts.join(", ")
        );
        let width = specs.iter().map(|(n, _)| n.id.len()).max().unwrap_or(0);
        let swidth = specs.iter().map(|(_, s)| s.status.len()).max().unwrap_or(0);
        for (n, s) in &specs {
            let _ = writeln!(out, "  {:<width$}  {:<swidth$}  {}", n.id, s.status, s.text);
        }
    }

    let issues: Vec<&Issue> = g
        .issues
        .iter()
        .filter(|i| !i.ignored)
        .filter(|i| files.contains(&&*i.file) || i.ids.iter().any(|x| ids.contains(&&**x)))
        .collect();
    if issues.is_empty() {
        let _ = writeln!(out, "\nNo open issues.");
    } else {
        let _ = writeln!(out, "\nOpen issues ({})", issues.len());
        for i in issues {
            let sev = match i.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            };
            let _ = writeln!(
                out,
                "  {}:{}  {sev}  {}  {}",
                i.file,
                i.pos.line,
                i.code.as_str(),
                i.message
            );
        }
    }
    Some(out)
}

/// The prompt asking Claude for ideas toward `goal` (IDEAS-2): the brief, the request from
/// the fix guide's "Ideas for a goal", and the shared rules.
pub fn prompt(ws: &Workspace, goal: &str) -> Option<String> {
    let text = brief(ws, goal)?;
    let g = ws.graph();
    let mut files: Vec<String> = g
        .node(goal)
        .map(|n| n.file.to_string())
        .into_iter()
        .collect();
    for n in &g.nodes {
        if let NodeData::Feature(f) = &n.data
            && f.goals.iter().any(|x| **x == *goal)
            && !files.iter().any(|x| *x == *n.file)
        {
            files.push(n.file.to_string());
        }
    }
    let files = files
        .iter()
        .map(|f| format!("@{f}"))
        .collect::<Vec<_>>()
        .join(" ");
    let guide = crate::fixes::guide();
    Some(
        guide
            .ideas
            .replace("{{goal}}", goal)
            .replace("{{brief}}", &text)
            .replace("{{files}}", &files)
            .replace("{{rules}}", &guide.rules),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shopfront() -> Workspace {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront");
        Workspace::open(&root).unwrap()
    }

    #[test]
    fn grow_orders() {
        let ws = shopfront();
        let b = brief(&ws, "GROW-ORDERS").unwrap();
        assert!(
            b.contains("paid orders per week · +9% → +15% by 2027-03-31"),
            "{b}"
        );
        assert!(b.contains("Checkout (CHECKOUT)"), "{b}");
        assert!(b.contains("Referral credit (REFERRAL)"), "{b}");
        assert!(b.contains("CHECKOUT-5  built"), "{b}");
        assert!(
            b.contains("clash  CHECKOUT-5 clashes with REFERRAL-2"),
            "{b}"
        );
        // Issues of other goals stay out.
        assert!(!b.contains("orphan-goal"), "{b}");
        assert_eq!(Some(b), brief(&ws, "GROW-ORDERS"));
    }

    /// IDEAS-2.
    #[test]
    fn prompt_for_grow_orders() {
        let ws = shopfront();
        let p = prompt(&ws, "GROW-ORDERS").unwrap();
        assert!(p.contains(&brief(&ws, "GROW-ORDERS").unwrap()));
        assert!(p.contains("at most three new specs"), "{p}");
        assert!(
            p.contains("@intent/goals/grow-paid-orders.md @intent/features/checkout.md @intent/features/referral-credit.md"),
            "{p}"
        );
        assert!(!p.contains("{{"), "{p}");
        assert!(p.trim_end().ends_with(&crate::fixes::guide().rules), "{p}");
        assert!(prompt(&ws, "CHECKOUT-5").is_none());
    }

    #[test]
    fn only_goals() {
        let ws = shopfront();
        assert!(brief(&ws, "CHECKOUT-5").is_none());
        assert!(brief(&ws, "NOPE").is_none());
        assert!(
            brief(&ws, "FEWER-TICKETS")
                .unwrap()
                .contains("No feature lists FEWER-TICKETS")
        );
    }
}
