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

/// One card in the Designs view (DESIGNS-1).
pub struct DesignCard {
    pub name: String,
    /// The features of the specs it shows, in graph order (DESIGNS-2).
    pub features: Vec<String>,
    /// Its file's issues that aren't ignored: index into `Graph::issues`, and the message.
    pub issues: Vec<(usize, String)>,
    /// How far it has got: the least advanced status among the specs it shows (DESIGNS-3).
    pub status: Option<String>,
    pub short_id: Option<String>,
    pub states: Vec<String>,
    /// The specs it shows, from its states or from their `Design:` lines, then the rules
    /// its states apply. Sorted, each once.
    pub specs: Vec<String>,
    pub rules: Vec<String>,
}

/// Every design in the repo, in graph order (by file).
/// `statuses` is the repo's status order (`Workspace::status_order`).
pub fn design_cards(g: &Graph, statuses: &[String]) -> Vec<DesignCard> {
    use plumb_core::EdgeKind;
    g.nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Design)
        .map(|n| {
            let NodeData::Design(d) = &n.data else {
                return DesignCard {
                    name: n.id.to_string(),
                    features: vec![],
                    issues: vec![],
                    status: None,
                    short_id: None,
                    states: vec![],
                    specs: vec![],
                    rules: vec![],
                };
            };
            let mut specs: Vec<String> = g
                .edges
                .iter()
                .filter_map(|e| match e.kind {
                    EdgeKind::Shows if e.from == n.id => Some(e.to.to_string()),
                    EdgeKind::Design if e.to == n.id => Some(e.from.to_string()),
                    _ => None,
                })
                .collect();
            specs.sort();
            specs.dedup();
            let mut rules: Vec<String> = d
                .states
                .iter()
                .flat_map(|s| s.rules.iter().map(|r| r.to_string()))
                .collect();
            rules.sort();
            rules.dedup();
            let mut features: Vec<String> = specs
                .iter()
                .filter_map(|id| what(g.node(id)?))
                .map(|w| w.feature.to_string())
                .collect();
            let order = |f: &String| g.nodes.iter().position(|n| *n.id == **f);
            features.sort_by_key(order);
            features.dedup();
            let issues = g
                .issues
                .iter()
                .enumerate()
                .filter(|(_, i)| !i.ignored && *i.file == *n.file)
                .map(|(ix, i)| (ix, i.message.clone()))
                .collect();
            let rank = |s: &str| statuses.iter().position(|o| o == s).unwrap_or(usize::MAX);
            let status = specs
                .iter()
                .filter_map(|id| what(g.node(id)?))
                .filter(|w| !w.retired)
                .map(|w| w.status.to_string())
                .min_by_key(|s| rank(s));
            DesignCard {
                name: n.id.to_string(),
                features,
                issues,
                status,
                short_id: d.short_id.clone(),
                states: d.states.iter().map(|s| s.name.clone()).collect(),
                specs,
                rules,
            }
        })
        .collect()
}

/// One component in the Designs view's Components switch (DESIGNS-6).
pub struct ComponentCard {
    pub tag: String,
    pub title: String,
    pub file: String,
    pub variants: Vec<String>,
    /// The designs that use it, in graph order.
    pub used_by: Vec<String>,
}

pub fn component_cards(g: &Graph) -> Vec<ComponentCard> {
    use plumb_core::EdgeKind;
    g.nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Component)
        .map(|n| {
            let mut used_by: Vec<String> = g
                .edges
                .iter()
                .filter(|e| e.kind == EdgeKind::Uses && e.to == n.id)
                .map(|e| e.from.to_string())
                .collect();
            used_by.sort_by_key(|d| g.nodes.iter().position(|x| *x.id == **d));
            used_by.dedup();
            ComponentCard {
                tag: n.id.to_string(),
                title: n.title.clone().unwrap_or_else(|| n.id.to_string()),
                file: n.file.to_string(),
                variants: match &n.data {
                    NodeData::Component(c) => c.variants.clone(),
                    _ => vec![],
                },
                used_by,
            }
        })
        .collect()
}

/// Whether a component matches the Designs filter: its tag, title, or a design using it.
pub fn component_matches(c: &ComponentCard, filter: &str) -> bool {
    let q = filter.trim().to_lowercase();
    q.is_empty()
        || std::iter::once(&c.tag)
            .chain(std::iter::once(&c.title))
            .chain(&c.used_by)
            .any(|s| s.to_lowercase().contains(&q))
}

/// The specs lint says need a design (DESIGNS-7): `(spec ID, its text)`, in issue order.
pub fn needs_design(g: &Graph) -> Vec<(String, String)> {
    g.issues
        .iter()
        .filter(|i| !i.ignored && i.code == plumb_core::Code::NeedsDesign)
        .filter_map(|i| {
            let id = i.ids.first()?;
            let text = g
                .node(id)
                .and_then(what)
                .map(|w| w.text.to_string())
                .unwrap_or_default();
            Some((id.to_string(), text))
        })
        .collect()
}

/// What the dock's Design tab shows for one design (DESIGNS-5).
pub struct DesignDetail {
    pub title: String,
    pub short_id: Option<String>,
    pub file: String,
    /// Each state with the specs and rules it links to, in document order.
    pub states: Vec<(String, Vec<String>, Vec<String>)>,
    /// Each component it uses: tag and the file of its page, if there is one.
    pub components: Vec<(String, Option<String>)>,
    /// Its file's issues that aren't ignored: index into `Graph::issues`, and the message.
    pub issues: Vec<(usize, String)>,
}

pub fn design_detail(g: &Graph, id: &str) -> Option<DesignDetail> {
    let n = g.node(id).filter(|n| n.kind == NodeKind::Design)?;
    let NodeData::Design(d) = &n.data else {
        return None;
    };
    Some(DesignDetail {
        title: n.title.clone().unwrap_or_else(|| n.id.to_string()),
        short_id: d.short_id.clone(),
        file: n.file.to_string(),
        states: d
            .states
            .iter()
            .map(|s| {
                (
                    s.name.clone(),
                    s.specs.iter().map(|x| x.to_string()).collect(),
                    s.rules.iter().map(|x| x.to_string()).collect(),
                )
            })
            .collect(),
        components: d
            .components
            .iter()
            .map(|c| (c.to_string(), g.node(c).map(|n| n.file.to_string())))
            .collect(),
        issues: g
            .issues
            .iter()
            .enumerate()
            .filter(|(_, i)| !i.ignored && *i.file == *n.file)
            .map(|(ix, i)| (ix, i.message.clone()))
            .collect(),
    })
}

/// The Designs view's groups (DESIGNS-2): `(key, title, card indexes)`, one per feature
/// that has designs, in graph order, then "Not linked" for designs that show no spec. A
/// design that shows specs of two features is in both.
pub fn design_groups(g: &Graph, cards: &[DesignCard]) -> Vec<(String, String, Vec<usize>)> {
    let mut out: Vec<(String, String, Vec<usize>)> = vec![];
    for n in g.nodes.iter().filter(|n| n.kind == NodeKind::Feature) {
        let ix: Vec<usize> = cards
            .iter()
            .enumerate()
            .filter(|(_, c)| c.features.iter().any(|f| *f == *n.id))
            .map(|(i, _)| i)
            .collect();
        if !ix.is_empty() {
            let title = n.title.clone().unwrap_or_else(|| n.id.to_string());
            out.push((n.id.to_string(), title, ix));
        }
    }
    let loose: Vec<usize> = cards
        .iter()
        .enumerate()
        .filter(|(_, c)| c.features.is_empty())
        .map(|(i, _)| i)
        .collect();
    if !loose.is_empty() {
        out.push((String::new(), "Not linked".into(), loose));
    }
    out
}

/// Whether a card matches the Designs filter (DESIGNS-4): the text, ignoring case, is in
/// its name, short ID, a feature, a spec or a rule. An empty filter matches every card.
pub fn design_matches(c: &DesignCard, filter: &str) -> bool {
    let q = filter.trim().to_lowercase();
    q.is_empty()
        || std::iter::once(&c.name)
            .chain(c.short_id.iter())
            .chain(&c.features)
            .chain(&c.specs)
            .chain(&c.rules)
            .any(|s| s.to_lowercase().contains(&q))
}

/// `D-COUPON · 3 states: empty, valid, invalid`.
pub fn design_summary(c: &DesignCard) -> String {
    let states = match c.states.len() {
        0 => "no states".to_owned(),
        1 => format!("1 state: {}", c.states.join(", ")),
        n => format!("{n} states: {}", c.states.join(", ")),
    };
    match &c.short_id {
        Some(s) => format!("{s} · {states}"),
        None => states,
    }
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
    fn shopfront_design_cards() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront");
        let ws = plumb_core::Workspace::open(&root).expect("fixture opens");
        let cards = design_cards(ws.graph(), &ws.status_order());
        let names: Vec<&str> = cards.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "checkout-totals",
                "coupon-field",
                "referral-banner",
                "signup-google"
            ]
        );
        let coupon = &cards[1];
        assert_eq!(
            design_summary(coupon),
            "D-COUPON · 3 states: empty, valid, invalid"
        );
        assert_eq!(coupon.specs, ["CHECKOUT-5", "CHECKOUT-6"]);
        assert_eq!(coupon.rules, ["RULE-A11Y", "RULE-COPY"]);
        assert!(cards[2].specs.is_empty());
        // DESIGNS-3: CHECKOUT-5 is built but CHECKOUT-6 an idea, so coupon-field is an idea.
        let status: Vec<Option<&str>> = cards.iter().map(|c| c.status.as_deref()).collect();
        assert_eq!(status, [Some("live"), Some("idea"), None, Some("agreed")]);
        // DESIGNS-4.
        let names = |q: &str| -> Vec<&str> {
            cards
                .iter()
                .filter(|c| design_matches(c, q))
                .map(|c| c.name.as_str())
                .collect()
        };
        assert_eq!(names("CHECKOUT-6"), ["coupon-field"]);
        assert_eq!(names("rule-a11y"), ["coupon-field", "signup-google"]);
        assert_eq!(names("  ").len(), 4);
        // DESIGNS-5.
        let d = design_detail(ws.graph(), "coupon-field").expect("detail");
        let states: Vec<&str> = d.states.iter().map(|s| s.0.as_str()).collect();
        assert_eq!(states, ["empty", "valid", "invalid"]);
        assert_eq!(d.states[1].1, ["CHECKOUT-5"]);
        let comps: Vec<(&str, Option<&str>)> = d
            .components
            .iter()
            .map(|(c, f)| (c.as_str(), f.as_deref()))
            .collect();
        assert_eq!(
            comps,
            [
                ("sf-input", Some("intent/designs/system/input.html")),
                ("sf-button", Some("intent/designs/system/button.html")),
                ("sf-message", Some("intent/designs/system/message.html")),
            ]
        );
        assert!(design_detail(ws.graph(), "CHECKOUT-5").is_none());
        // DESIGNS-6.
        let comps = component_cards(ws.graph());
        let tags: Vec<&str> = comps.iter().map(|c| c.tag.as_str()).collect();
        assert_eq!(tags, ["sf-button", "sf-input", "sf-message"]);
        let msg = &comps[2];
        assert_eq!(msg.variants, ["success", "error", "info"]);
        assert_eq!(msg.used_by, ["coupon-field", "referral-banner"]);
        // DESIGNS-7.
        let needs: Vec<String> = needs_design(ws.graph()).into_iter().map(|n| n.0).collect();
        assert_eq!(needs, ["REFERRAL-2"]);
    }

    #[test]
    fn shopfront_design_groups() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront");
        let ws = plumb_core::Workspace::open(&root).expect("fixture opens");
        let g = ws.graph();
        let cards = design_cards(g, &ws.status_order());
        let groups: Vec<(String, Vec<&str>)> = design_groups(g, &cards)
            .into_iter()
            .map(|(_, title, ix)| (title, ix.iter().map(|&i| cards[i].name.as_str()).collect()))
            .collect();
        assert_eq!(
            groups,
            [
                (
                    "Checkout".to_owned(),
                    vec!["checkout-totals", "coupon-field"]
                ),
                ("Sign in with Google".to_owned(), vec!["signup-google"]),
                ("Not linked".to_owned(), vec!["referral-banner"]),
            ]
        );
        let banner = &cards[2];
        assert!(
            banner
                .issues
                .iter()
                .any(|(ix, _)| g.issues[*ix].code == plumb_core::Code::OrphanDesign)
        );
    }
}
