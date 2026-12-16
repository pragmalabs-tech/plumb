//! Builds the graph from the per-file models: indexes every node, resolves refs into edges
//! (or `broken-link` issues), fills each what's status from the ledger, runs lint, and sorts
//! everything into a deterministic order. O(nodes + refs), in memory.

use std::collections::{BTreeMap, HashMap};

use crate::config::Config;
use crate::file::{FileKind, FileModel, LedgerRow, StatusDef, Target};
use crate::lint;
use crate::model::{Code, Edge, Graph, Id, Issue, Node, NodeData, NodeKind, RelPath};
use crate::text::Pos;

/// Files outside the intent folder that links and rule sources point at.
/// A key that is present exists; its value is the text when the file is UTF-8 text.
#[derive(Debug, Clone, Default)]
pub struct DocStore {
    pub entries: BTreeMap<String, Option<String>>,
}

impl DocStore {
    pub fn text(&self, path: &str) -> Option<&str> {
        self.entries.get(path)?.as_deref()
    }
}

/// Lookups by namespace. IDs (whys, features, whats, rules) share one namespace.
#[derive(Default)]
pub struct Index {
    pub ids: HashMap<Id, usize>,
    pub designs: HashMap<Id, usize>,
    pub components: HashMap<Id, usize>,
    pub journeys: HashMap<Id, usize>,
}

/// Everything lint needs, built once per rebuild.
pub struct Ctx<'a> {
    pub config: &'a Config,
    pub files: &'a BTreeMap<RelPath, FileModel>,
    pub docs: &'a DocStore,
    pub nodes: &'a [Node],
    pub edges: &'a [Edge],
    pub index: &'a Index,
    pub statuses: &'a [StatusDef],
    pub ledger: &'a [(RelPath, LedgerRow)],
}

impl Ctx<'_> {
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.index.ids.get(id).and_then(|&i| self.nodes.get(i))
    }

    pub fn status_index(&self, name: &str) -> Option<usize> {
        self.statuses.iter().position(|s| s.name == name)
    }
}

/// The default statuses when `statuses.md` lists none.
fn default_statuses() -> Vec<StatusDef> {
    [
        ("idea", None),
        ("agreed", Some("review PR #N or commit SHA")),
        ("built", Some("PR #N or commit SHA")),
        ("live", Some("deploy #N")),
        ("retired", None),
    ]
    .into_iter()
    .map(|(n, e)| StatusDef {
        name: n.into(),
        evidence: e.map(Into::into),
    })
    .collect()
}

/// The repo's statuses in order: `statuses.md`'s list, or the defaults when it has none.
pub fn status_defs(files: &BTreeMap<RelPath, FileModel>) -> Vec<StatusDef> {
    let statuses: Vec<StatusDef> = files
        .values()
        .filter(|f| f.kind == FileKind::Statuses)
        .flat_map(|f| f.facts.statuses.iter().cloned())
        .collect();
    if statuses.is_empty() {
        default_statuses()
    } else {
        statuses
    }
}

/// `intent.toml` `[lint]`: drop codes that are off, and set the severity of the rest.
fn apply_levels(issues: &mut Vec<Issue>, config: &Config) {
    use crate::model::Severity;
    issues.retain_mut(|i| {
        match config.lint.get(i.code.as_str()).map(String::as_str) {
            Some("off") => return false,
            Some("error") => i.severity = Severity::Error,
            Some("warning") => i.severity = Severity::Warning,
            _ => return i.code.on_by_default(),
        }
        true
    });
}

pub fn build(
    files: &BTreeMap<RelPath, FileModel>,
    docs: &DocStore,
    config: &Config,
    extra_issues: Vec<Issue>,
) -> Graph {
    let mut issues = extra_issues;
    let mut nodes: Vec<Node> = files
        .values()
        .flat_map(|f| f.nodes.iter().cloned())
        .collect();
    for f in files.values() {
        issues.extend(f.issues.iter().cloned());
    }

    // Foundation facts.
    let statuses = status_defs(files);
    let ledger: Vec<(RelPath, LedgerRow)> = files
        .values()
        .filter(|f| f.kind == FileKind::Ledger)
        .flat_map(|f| f.facts.ledger.iter().map(|r| (f.path.clone(), r.clone())))
        .collect();
    let mut row_of: HashMap<&str, &LedgerRow> = HashMap::new();
    for (_, row) in &ledger {
        // Rows are added as a spec moves on, so the last one is where it stands (FORMAT-4).
        row_of.insert(&row.id, row);
    }

    // Status of each what: from the ledger only (format-spec §5.2, §11.7).
    let first = statuses
        .first()
        .map_or("idea", |s| s.name.as_str())
        .to_owned();
    for n in &mut nodes {
        if let NodeData::Spec(w) = &mut n.data {
            match row_of.get(&*n.id) {
                Some(row) => {
                    w.status = row.status.as_str().into();
                    w.status_since = (!row.since.is_empty()).then(|| row.since.clone());
                    w.evidence = row.evidence.clone();
                }
                None if w.retired => w.status = "retired".into(),
                None => w.status = first.as_str().into(),
            }
        }
    }

    // Doc nodes for every link and rule source that points at an existing file.
    let mut doc_ids: BTreeMap<String, ()> = BTreeMap::new();
    for f in files.values() {
        for r in &f.refs {
            if let Target::Doc(Ok(p)) = &r.target
                && (docs.entries.contains_key(p) || files.contains_key(p.as_str()))
            {
                doc_ids.insert(p.clone(), ());
            }
        }
    }
    for p in doc_ids.keys() {
        if nodes
            .iter()
            .any(|n| n.kind == NodeKind::Vision && *n.id == **p)
        {
            continue; // the vision's own node has this ID
        }
        nodes.push(Node {
            kind: NodeKind::Doc,
            id: p.as_str().into(),
            title: None,
            summary: None,
            file: p.as_str().into(),
            span: None,
            data: NodeData::None(Default::default()),
        });
    }

    // Deterministic order: by file, then by position (kind breaks ties for whole-file nodes).
    nodes.sort_by(|a, b| {
        let key = |n: &Node| (n.file.clone(), n.span.map_or(0, |s| s.start), n.kind);
        key(a).cmp(&key(b)).then_with(|| a.id.cmp(&b.id))
    });

    // Index, reporting duplicates at every later definition.
    let mut index = Index::default();
    for (i, n) in nodes.iter().enumerate() {
        let map = match n.kind {
            NodeKind::Goal
            | NodeKind::Feature
            | NodeKind::Spec
            | NodeKind::Rule
            | NodeKind::Decision
            | NodeKind::Mission
            | NodeKind::Idea
            | NodeKind::Agent => &mut index.ids,
            NodeKind::Design => &mut index.designs,
            NodeKind::Component => &mut index.components,
            NodeKind::Journey => &mut index.journeys,
            NodeKind::Doc | NodeKind::Vision => continue,
        };
        if let Some(&first) = map.get(&n.id) {
            if n.kind != NodeKind::Journey {
                let other = nodes.get(first);
                let pos = n.span.map_or(Pos { line: 1, col: 1 }, |s| s.pos());
                let where_ = other.map_or(String::new(), |o| {
                    let line = o.span.map_or(1, |s| s.line);
                    format!(" (first at {}:{line})", o.file)
                });
                issues.push(issue(
                    Code::DuplicateId,
                    &n.file,
                    pos,
                    format!(
                        "{} is defined more than once{where_}. Renumber the one with no ledger row to the next free number.",
                        n.id
                    ),
                    vec![n.id.clone()],
                ));
            }
        } else {
            map.insert(n.id.clone(), i);
        }
    }

    // Resolve refs.
    let has_vision = nodes.iter().any(|n| n.kind == NodeKind::Vision);
    let is_a = |id: &Id, kind: NodeKind| {
        index
            .ids
            .get(id)
            .and_then(|&i| nodes.get(i))
            .is_some_and(|n| n.kind == kind)
    };
    let mut edges = Vec::new();
    for f in files.values() {
        for r in &f.refs {
            let resolved: Option<Id> = match &r.target {
                Target::Id(id) | Target::SoftId(id) => {
                    index.ids.contains_key(id).then(|| id.clone())
                }
                Target::Design(d) => index.designs.contains_key(d).then(|| d.clone()),
                Target::Journey(j) => index.journeys.contains_key(j).then(|| j.clone()),
                Target::Mission(m) => is_a(m, NodeKind::Mission).then(|| m.clone()),
                Target::Goal(x) => is_a(x, NodeKind::Goal).then(|| x.clone()),
                Target::Feature(x) => is_a(x, NodeKind::Feature).then(|| x.clone()),
                Target::Component(c) => index.components.contains_key(c).then(|| c.clone()),
                Target::Doc(Ok(p)) => doc_ids.contains_key(p).then(|| p.as_str().into()),
                Target::Doc(Err(_)) => None,
            };
            match resolved {
                Some(to) => edges.push(Edge {
                    from: r.from.clone(),
                    to,
                    kind: r.kind,
                    file: Some(f.path.clone()),
                    at: Some(r.pos),
                }),
                None => {
                    // With no vision there are no missions: `no-vision` says so once (VISION-3).
                    if matches!(r.target, Target::SoftId(_))
                        || (!has_vision && matches!(r.target, Target::Mission(_)))
                    {
                        continue;
                    }
                    let message = broken_message(config, &r.written, &r.target);
                    let ids =
                        if index.ids.contains_key(&r.from) || index.designs.contains_key(&r.from) {
                            vec![r.from.clone()]
                        } else {
                            vec![]
                        };
                    issues.push(issue(Code::BrokenLink, &f.path, r.pos, message, ids));
                }
            }
        }
    }
    edges.sort_by(|a, b| {
        let key = |e: &Edge| (e.file.clone(), e.at, e.kind, e.to.clone(), e.from.clone());
        key(a).cmp(&key(b))
    });

    let ctx = Ctx {
        config,
        files,
        docs,
        nodes: &nodes,
        edges: &edges,
        index: &index,
        statuses: &statuses,
        ledger: &ledger,
    };
    issues.extend(lint::run(&ctx));
    apply_levels(&mut issues, config);

    for i in &mut issues {
        if let Some(f) = files.get(&i.file) {
            i.ignored = f.ignores.contains(&(i.pos.line, i.code));
        }
    }
    issues.sort_by(|a, b| {
        a.sort_key()
            .cmp(&b.sort_key())
            .then_with(|| a.message.cmp(&b.message))
    });
    issues.dedup();
    crate::stage::fill(&mut nodes, &edges, &issues, &statuses);

    Graph {
        version: crate::model::MODEL_VERSION,
        root: config.root.clone(),
        nodes,
        edges,
        issues,
    }
}

pub(crate) fn issue(code: Code, file: &RelPath, pos: Pos, message: String, ids: Vec<Id>) -> Issue {
    Issue {
        code,
        severity: code.severity(),
        file: file.clone(),
        pos,
        message,
        ids,
        ignored: false,
    }
}

fn broken_message(config: &Config, written: &str, target: &Target) -> String {
    match target {
        Target::Id(id) | Target::SoftId(id) => {
            format!(
                "{written} points at nothing: no goal, feature, spec, rule, decision or mission is called {id}."
            )
        }
        Target::Design(d) => format!(
            "{written} points to {}/designs/{d}.html, which doesn't exist.",
            config.root
        ),
        Target::Journey(j) => {
            format!("{written}: there is no journey called {j} in journeys.md.")
        }
        Target::Goal(x) => {
            format!("{written} points at nothing: no goal is called {x}.")
        }
        Target::Feature(x) => {
            format!("{written} points at nothing: no feature is called {x}.")
        }
        Target::Mission(m) => {
            format!(
                "{written}: there is no mission called {m} in {}/vision.md.",
                config.root
            )
        }
        Target::Component(c) => {
            let name = c
                .strip_prefix(config.component_prefix.as_str())
                .unwrap_or(c);
            format!(
                "{written} has no component page at {}/designs/system/{name}.html.",
                config.root
            )
        }
        Target::Doc(Ok(p)) => format!("{written} points to {p}, which doesn't exist."),
        Target::Doc(Err(_)) => format!("{written} points outside the repo."),
    }
}
