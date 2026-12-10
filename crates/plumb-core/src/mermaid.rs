//! Mermaid flowcharts in Markdown code blocks (READ-10, READ-11).
//!
//! Reads the subset Plumb draws: `flowchart` or `graph` with a direction, nodes with
//! `[ ]`, `( )`, `(( ))`, `([ ])`, `{ }` shapes, chains of edges (`-->`, `---`, `-.->`,
//! `-.-`, `==>`, `===`), labels written `|label|` or `-- label -->`, and `&` between nodes.
//! Styling lines (`classDef`, `class`, `style`, `linkStyle`, `click`), comments (`%%`) and
//! `subgraph`/`end` are skipped. Anything else becomes a [`Problem`] with a position,
//! never a panic.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Direction {
    /// Top to bottom (`TD` or `TB`).
    Down,
    /// Bottom to top (`BT`).
    Up,
    /// Left to right (`LR`).
    Right,
    /// Right to left (`RL`).
    Left,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Shape {
    Box,
    Round,
    Circle,
    Diamond,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub shape: Shape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Stroke {
    Solid,
    Dotted,
    Thick,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Edge {
    /// Indexes into [`Flowchart::nodes`].
    pub from: usize,
    pub to: usize,
    pub label: Option<String>,
    pub stroke: Stroke,
    pub arrow: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Flowchart {
    pub direction: Direction,
    /// In the order they first appear.
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

/// Why a block can't be drawn. `line` and `col` are 1-based inside the block's text
/// (columns count chars); `None` when the problem is the whole block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub message: String,
    pub at: Option<(u32, u32)>,
}

const SKIP: [&str; 7] = [
    "classDef ",
    "class ",
    "style ",
    "linkStyle ",
    "click ",
    "subgraph",
    "direction ",
];

/// Parses a Mermaid block. Only flowcharts are drawn; any other diagram is a problem that
/// says so.
pub fn parse(text: &str) -> Result<Flowchart, Problem> {
    let mut lines = text
        .lines()
        .enumerate()
        .map(|(i, l)| (u32::try_from(i).unwrap_or(u32::MAX).saturating_add(1), l));
    let (header_line, header) = loop {
        match lines.next() {
            Some((_, l)) if l.trim().is_empty() || l.trim_start().starts_with("%%") => {}
            Some(x) => break x,
            None => {
                return Err(Problem {
                    message: "The diagram is empty.".into(),
                    at: None,
                });
            }
        }
    };
    // `graph LR; A --> B` may follow the header on the same line.
    let (head, rest) = header.split_once(';').unwrap_or((header, ""));
    let mut words = head.split_whitespace();
    let kind = words.next().unwrap_or("");
    if kind != "flowchart" && kind != "graph" {
        return Err(Problem {
            message: "Plumb draws Mermaid flowcharts only".into(),
            at: None,
        });
    }
    let direction = match words.next() {
        None | Some("TD") | Some("TB") => Direction::Down,
        Some("BT") => Direction::Up,
        Some("LR") => Direction::Right,
        Some("RL") => Direction::Left,
        Some(other) => {
            let col = col_of(header, other);
            return Err(Problem {
                message: format!("`{other}` isn't a direction (TD, TB, BT, LR or RL)."),
                at: Some((header_line, col)),
            });
        }
    };
    let mut chart = Flowchart {
        direction,
        nodes: vec![],
        edges: vec![],
    };
    let head_len = u32::try_from(head.chars().count()).unwrap_or(0);
    let mut stmts: Vec<(u32, u32, &str)> = vec![];
    let mut col = head_len + 2;
    for part in rest.split(';') {
        stmts.push((header_line, col, part));
        col = col.saturating_add(u32::try_from(part.chars().count()).unwrap_or(0) + 1);
    }
    for (n, line) in lines {
        let mut col = 1u32;
        for part in line.split(';') {
            stmts.push((n, col, part));
            col = col.saturating_add(u32::try_from(part.chars().count()).unwrap_or(0) + 1);
        }
    }
    for (line, col, stmt) in stmts {
        let trimmed = stmt.trim_start();
        let t = trimmed.trim_end();
        if t.is_empty()
            || t.starts_with("%%")
            || t == "end"
            || SKIP.iter().any(|s| t.starts_with(s))
        {
            continue;
        }
        let lead = u32::try_from(stmt.chars().count() - trimmed.chars().count()).unwrap_or(0);
        statement(&mut chart, t, line, col + lead)?;
    }
    if chart.nodes.is_empty() {
        return Err(Problem {
            message: "The flowchart has no nodes.".into(),
            at: None,
        });
    }
    Ok(chart)
}

fn col_of(line: &str, word: &str) -> u32 {
    let byte = line.find(word).unwrap_or(0);
    u32::try_from(line.get(..byte).map_or(0, |s| s.chars().count())).unwrap_or(0) + 1
}

/// A cursor over one statement's chars, keeping the column for problems.
struct Cur<'a> {
    chars: Vec<char>,
    i: usize,
    line: u32,
    col: u32,
    _text: &'a str,
}

impl Cur<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.i).copied()
    }
    fn peek_at(&self, k: usize) -> Option<char> {
        self.chars.get(self.i + k).copied()
    }
    fn starts(&self, s: &str) -> bool {
        s.chars()
            .enumerate()
            .all(|(k, c)| self.peek_at(k) == Some(c))
    }
    fn skip_ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.i += 1;
        }
    }
    fn problem(&self, message: String) -> Problem {
        let col = self.col + u32::try_from(self.i).unwrap_or(0);
        Problem {
            message,
            at: Some((self.line, col)),
        }
    }
}

fn statement(chart: &mut Flowchart, text: &str, line: u32, col: u32) -> Result<(), Problem> {
    let mut c = Cur {
        chars: text.chars().collect(),
        i: 0,
        line,
        col,
        _text: text,
    };
    let mut left = node_group(chart, &mut c)?;
    loop {
        c.skip_ws();
        if c.peek().is_none() {
            return Ok(());
        }
        let (stroke, arrow, mut label) = edge(&mut c)?;
        c.skip_ws();
        if c.peek() == Some('|') {
            label = Some(pipe_label(&mut c)?);
        }
        let right = node_group(chart, &mut c)?;
        for &from in &left {
            for &to in &right {
                chart.edges.push(Edge {
                    from,
                    to,
                    label: label.clone(),
                    stroke,
                    arrow,
                });
            }
        }
        left = right;
    }
}

/// `A`, `A[label]`, or `A & B`: the indexes of the nodes.
fn node_group(chart: &mut Flowchart, c: &mut Cur) -> Result<Vec<usize>, Problem> {
    let mut out = vec![node(chart, c)?];
    loop {
        c.skip_ws();
        if c.peek() == Some('&') {
            c.i += 1;
            c.skip_ws();
            out.push(node(chart, c)?);
        } else {
            return Ok(out);
        }
    }
}

fn is_id_char(c: &Cur, ch: char) -> bool {
    if ch.is_alphanumeric() || ch == '_' {
        return true;
    }
    // A hyphen is part of an ID unless it starts an edge (`--`, `-.`).
    ch == '-' && !matches!(c.peek_at(1), Some('-') | Some('.') | Some('>'))
}

fn node(chart: &mut Flowchart, c: &mut Cur) -> Result<usize, Problem> {
    c.skip_ws();
    let start = c.i;
    while let Some(ch) = c.peek() {
        if is_id_char(c, ch) {
            c.i += 1;
        } else {
            break;
        }
    }
    let id: String = c.chars.get(start..c.i).unwrap_or(&[]).iter().collect();
    if id.is_empty() {
        return Err(match c.peek() {
            Some(ch) => c.problem(format!("Expected a node name, found `{ch}`.")),
            None => c.problem("Expected a node after the edge.".into()),
        });
    }
    let shape = [
        ("((", "))", Shape::Circle),
        ("([", "])", Shape::Round),
        ("[", "]", Shape::Box),
        ("(", ")", Shape::Round),
        ("{", "}", Shape::Diamond),
    ]
    .into_iter()
    .find(|(open, _, _)| c.starts(open));
    let found = match shape {
        Some((open, close, shape)) => {
            let at = c.i;
            c.i += open.chars().count();
            let label_start = c.i;
            let mut quoted = false;
            loop {
                if c.peek().is_none() {
                    c.i = at;
                    return Err(c.problem(format!("`{open}` is never closed with `{close}`.")));
                }
                if c.peek() == Some('"') {
                    quoted = !quoted;
                } else if !quoted && c.starts(close) {
                    break;
                }
                c.i += 1;
            }
            let raw: String = c
                .chars
                .get(label_start..c.i)
                .unwrap_or(&[])
                .iter()
                .collect();
            c.i += close.chars().count();
            let label = raw.trim().trim_matches('"').to_owned();
            Some((label, shape))
        }
        None => None,
    };
    let ix = match chart.nodes.iter().position(|n| n.id == id) {
        Some(ix) => ix,
        None => {
            chart.nodes.push(Node {
                id: id.clone(),
                label: id.clone(),
                shape: Shape::Box,
            });
            chart.nodes.len() - 1
        }
    };
    if let (Some((label, shape)), Some(n)) = (found, chart.nodes.get_mut(ix)) {
        n.label = label;
        n.shape = shape;
    }
    Ok(ix)
}

/// An edge: its stroke, whether it has an arrowhead, and a `-- label -->` label.
fn edge(c: &mut Cur) -> Result<(Stroke, bool, Option<String>), Problem> {
    let ops: [(&str, Stroke, bool); 6] = [
        ("-.->", Stroke::Dotted, true),
        ("-.-", Stroke::Dotted, false),
        ("==>", Stroke::Thick, true),
        ("===", Stroke::Thick, false),
        ("-->", Stroke::Solid, true),
        ("---", Stroke::Solid, false),
    ];
    for (op, stroke, arrow) in ops {
        if c.starts(op) {
            c.i += op.chars().count();
            // Longer runs (`---->`) are the same edge, drawn longer in Mermaid.
            while matches!(c.peek(), Some('-') | Some('=') | Some('.')) {
                c.i += 1;
            }
            if c.peek() == Some('>') {
                c.i += 1;
            }
            return Ok((stroke, arrow, None));
        }
    }
    // `-- text -->`, `-. text .->` and `== text ==>`.
    for (open, close, stroke) in [
        ("--", "-->", Stroke::Solid),
        ("-.", ".->", Stroke::Dotted),
        ("==", "==>", Stroke::Thick),
    ] {
        if c.starts(open) {
            let at = c.i;
            c.i += open.chars().count();
            let start = c.i;
            while c.peek().is_some() && !c.starts(close) {
                c.i += 1;
            }
            if c.peek().is_none() {
                c.i = at;
                return Err(c.problem(format!(
                    "The edge label after `{open}` never ends with `{close}`."
                )));
            }
            let label: String = c.chars.get(start..c.i).unwrap_or(&[]).iter().collect();
            c.i += close.chars().count();
            return Ok((stroke, true, Some(label.trim().to_owned())));
        }
    }
    Err(match c.peek() {
        Some(ch) => c.problem(format!("Expected an edge such as `-->`, found `{ch}`.")),
        None => c.problem("Expected an edge.".into()),
    })
}

fn pipe_label(c: &mut Cur) -> Result<String, Problem> {
    let at = c.i;
    c.i += 1;
    let start = c.i;
    while c.peek().is_some_and(|ch| ch != '|') {
        c.i += 1;
    }
    if c.peek().is_none() {
        c.i = at;
        return Err(c.problem("`|` is never closed.".into()));
    }
    let label: String = c.chars.get(start..c.i).unwrap_or(&[]).iter().collect();
    c.i += 1;
    Ok(label.trim().trim_matches('"').to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(f: &Flowchart) -> Vec<&str> {
        f.nodes.iter().map(|n| n.label.as_str()).collect()
    }

    fn pairs(f: &Flowchart) -> Vec<(&str, &str)> {
        f.edges
            .iter()
            .filter_map(|e| {
                Some((
                    f.nodes.get(e.from)?.id.as_str(),
                    f.nodes.get(e.to)?.id.as_str(),
                ))
            })
            .collect()
    }

    #[test]
    fn crate_diagram() {
        let f = parse(
            "flowchart LR\n  cli[plumb-cli] --> core[plumb-core]\n  app[plumb-app] --> core\n  app --> ui[plumb-ui]\n  app --> term[plumb-term]\n",
        )
        .expect("parses");
        assert_eq!(f.direction, Direction::Right);
        assert_eq!(
            labels(&f),
            [
                "plumb-cli",
                "plumb-core",
                "plumb-app",
                "plumb-ui",
                "plumb-term"
            ]
        );
        assert_eq!(
            pairs(&f),
            [
                ("cli", "core"),
                ("app", "core"),
                ("app", "ui"),
                ("app", "term")
            ]
        );
    }

    #[test]
    fn shapes_labels_chains_and_groups() {
        let f = parse(
            "graph TD\n%% a comment\nA((start)) -->|go| B{ok?} -. no .-> C(\"retry, once\")\nB ==> D & E\nclassDef x fill:#f00\nstyle A fill:#fff\n",
        )
        .expect("parses");
        assert_eq!(f.direction, Direction::Down);
        let shapes: Vec<Shape> = f.nodes.iter().map(|n| n.shape).collect();
        assert_eq!(
            shapes,
            [
                Shape::Circle,
                Shape::Diamond,
                Shape::Round,
                Shape::Box,
                Shape::Box
            ]
        );
        assert_eq!(labels(&f), ["start", "ok?", "retry, once", "D", "E"]);
        assert_eq!(pairs(&f), [("A", "B"), ("B", "C"), ("B", "D"), ("B", "E")]);
        let e: Vec<(Option<&str>, Stroke)> = f
            .edges
            .iter()
            .map(|e| (e.label.as_deref(), e.stroke))
            .collect();
        assert_eq!(
            e,
            [
                (Some("go"), Stroke::Solid),
                (Some("no"), Stroke::Dotted),
                (None, Stroke::Thick),
                (None, Stroke::Thick)
            ]
        );
    }

    #[test]
    fn semicolons_and_header_statements() {
        let f = parse("graph LR; a-->b; b---c").expect("parses");
        assert_eq!(pairs(&f), [("a", "b"), ("b", "c")]);
        assert!(!f.edges.get(1).is_some_and(|e| e.arrow));
    }

    #[test]
    fn other_diagrams_are_not_drawn() {
        let p = parse("sequenceDiagram\n  A->>B: hi\n").expect_err("not a flowchart");
        assert_eq!(p.message, "Plumb draws Mermaid flowcharts only");
        assert_eq!(p.at, None);
    }

    #[test]
    fn unclosed_bracket_has_a_position() {
        let p = parse("flowchart TD\n  A --> B[oops\n").expect_err("unclosed");
        assert_eq!(p.at, Some((2, 10)));
        assert!(p.message.contains("never closed"), "{}", p.message);
    }

    #[test]
    fn never_panics_on_any_prefix() {
        let text = "flowchart LR\n  a((x)) -- y --> b{z} -.-> c([w]) ==> d & e\n  f -->|q| g\n";
        for end in 0..=text.len() {
            if let Some(t) = text.get(..end) {
                let _ = parse(t);
            }
        }
    }
}
