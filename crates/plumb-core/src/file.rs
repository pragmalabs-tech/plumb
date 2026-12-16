//! What one file contributes: nodes, refs (links not yet resolved), facts, parse-time issues
//! and ignore comments. [`parse_file`] is pure and `Send`, so callers can parse files in
//! parallel, and re-parsing one changed file never needs the others.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use crate::config::Config;
use crate::foundation;
use crate::html::{self, Tok};
use crate::ids::{self, TagKind};
use crate::md::{self, FrontValue, Md};
use crate::model::{
    AgentData, Check, Code, ComponentData, DecisionData, DesignData, DesignState, EdgeKind,
    FeatureData, GoalData, Id, IdeaData, Issue, MissionData, Node, NodeData, NodeKind, RelPath,
    SpecData, Stage, VisionData,
};
use crate::text::{LineIndex, Pos};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Agent,
    Idea,
    Vision,
    Goal,
    Feature,
    Decision,
    Statuses,
    Ledger,
    Rules,
    Glossary,
    Journeys,
    Design,
    Component,
    /// Not an intent file: ignored (format-spec §2).
    Other,
}

impl FileKind {
    /// The kind of a repo-relative path, given the intent folder name.
    pub fn of(path: &str, root: &str) -> FileKind {
        let Some(rel) = path.strip_prefix(root).and_then(|p| p.strip_prefix('/')) else {
            return FileKind::Other;
        };
        let parts: Vec<&str> = rel.split('/').collect();
        match parts.as_slice() {
            ["agents", f] if f.ends_with(".md") => FileKind::Agent,
            ["ideas", f] if f.ends_with(".md") => FileKind::Idea,
            ["vision.md"] => FileKind::Vision,
            ["_foundation", "statuses.md"] => FileKind::Statuses,
            ["_foundation", "status.md"] => FileKind::Ledger,
            ["_foundation", "rules.md"] => FileKind::Rules,
            ["_foundation", "glossary.md"] => FileKind::Glossary,
            ["_foundation", "journeys.md"] => FileKind::Journeys,
            ["goals", f] if f.ends_with(".md") => FileKind::Goal,
            ["features", f] if f.ends_with(".md") => FileKind::Feature,
            ["decisions", f] if f.ends_with(".md") => FileKind::Decision,
            ["designs", "system", f] if f.ends_with(".html") => FileKind::Component,
            ["designs", f] if f.ends_with(".html") => FileKind::Design,
            _ => FileKind::Other,
        }
    }
}

/// Where a ref points before linking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Must resolve to a why, feature, what or rule.
    Id(Id),
    /// Resolves if the ID exists; otherwise ignored (format-spec §11.6).
    SoftId(Id),
    Design(Id),
    Journey(Id),
    /// Must resolve to a goal.
    Goal(Id),
    /// Must resolve to a feature.
    Feature(Id),
    /// Must resolve to a mission in `vision.md`.
    Mission(Id),
    Component(Id),
    /// A file, as a repo-relative path. `Err` holds a link that leaves the repo.
    Doc(Result<String, String>),
}

/// A link as written, resolved into an edge (or a `broken-link`) by `link`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ref {
    pub from: Id,
    pub kind: EdgeKind,
    pub target: Target,
    pub pos: Pos,
    /// How it was written, for messages: `Design: referral-banner-v2`, `#RULE-X`, `[Billing](…)`.
    pub written: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusDef {
    pub name: String,
    pub evidence: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerRow {
    pub id: Id,
    pub status: String,
    pub since: String,
    pub evidence: Vec<String>,
    pub pos: Pos,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleSource {
    pub rule: Id,
    /// Repo-relative path of the source doc.
    pub path: String,
    pub fragment: String,
    pub key_pos: Pos,
    pub value_pos: Pos,
    /// End of the `Source:` line, where `rehash` inserts a `Source hash:` line if missing.
    pub line_end: usize,
    /// The text before the key on the `Source:` line, such as `  - `.
    pub prefix: String,
    pub hash: Option<String>,
    pub hash_key_pos: Option<Pos>,
    /// Byte range of the hash value, for `rehash`.
    pub hash_range: Option<Range<usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhatFacts {
    pub id: Id,
    pub retired: bool,
    pub seen_by: Option<String>,
    pub text: String,
    pub text_pos: Pos,
    pub done_when: Option<(String, Pos)>,
    /// Has a `Checked by:` line, readable or not.
    pub has_check: bool,
    pub pos: Pos,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    pub statuses: Vec<StatusDef>,
    pub has_ledger: bool,
    pub ledger: Vec<LedgerRow>,
    /// `None` when the file has no `## How words` section.
    pub how_words: Option<Vec<String>>,
    pub rule_sources: Vec<RuleSource>,
    pub whats: Vec<WhatFacts>,
    /// A design with at least one `data-spec`.
    pub links_specs: bool,
}

#[derive(Debug, Clone)]
pub struct FileModel {
    pub path: RelPath,
    pub kind: FileKind,
    /// Hash of the text, to skip re-parsing unchanged files.
    pub hash: u64,
    pub nodes: Vec<Node>,
    pub refs: Vec<Ref>,
    pub facts: Facts,
    /// Parse-time issues (`parse`).
    pub issues: Vec<Issue>,
    /// `(line, code)`: an issue on `line` with `code` is ignored.
    pub ignores: Vec<(u32, Code)>,
}

impl FileModel {
    pub(crate) fn issue(&mut self, code: Code, pos: Pos, message: String, ids: Vec<Id>) {
        self.issues.push(Issue {
            code,
            severity: code.severity(),
            file: self.path.clone(),
            pos,
            message,
            ids,
            ignored: false,
        });
    }

    pub(crate) fn refs_source(&mut self, s: &RuleSource) {
        self.refs.push(Ref {
            from: s.rule.clone(),
            kind: EdgeKind::Source,
            target: Target::Doc(Ok(s.path.clone())),
            pos: s.value_pos,
            written: format!("Source: {}", s.path),
        });
    }
}

pub fn text_hash(text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// Reads one file into a [`FileModel`]. Never panics; problems become `parse` issues.
pub fn parse_file(path: &str, text: &str, config: &Config) -> FileModel {
    let kind = FileKind::of(path, &config.root);
    let mut file = FileModel {
        path: path.into(),
        kind,
        hash: text_hash(text),
        nodes: Vec::new(),
        refs: Vec::new(),
        facts: Facts::default(),
        issues: Vec::new(),
        ignores: ignores(text),
    };
    let ix = LineIndex::new(text);
    match kind {
        FileKind::Other => {}
        FileKind::Design | FileKind::Component => html_file(text, &ix, config, &mut file),
        _ => {
            let md = Md::parse(text);
            match kind {
                FileKind::Vision => vision(text, &md, &ix, &mut file),
                FileKind::Agent => agent(text, &md, &ix, &mut file),
                FileKind::Idea => idea(text, &md, &ix, &mut file),
                FileKind::Goal => goal(text, &md, &ix, &mut file),
                FileKind::Feature => feature(text, &md, &ix, &mut file),
                FileKind::Decision => decision(text, &md, &ix, &mut file),
                FileKind::Statuses => foundation::statuses(text, &md, &mut file),
                FileKind::Ledger => foundation::ledger(&md, &ix, &mut file),
                FileKind::Rules => foundation::rules(text, &md, &ix, &mut file),
                FileKind::Glossary => foundation::how_words(text, &md, &mut file),
                FileKind::Journeys => foundation::journeys(text, &md, &ix, &mut file),
                _ => {}
            }
            // An idea keeps the words as said, so a `#word` in it is never a broken link.
            if kind != FileKind::Idea {
                prose_links(text, &md, &ix, &mut file);
            }
        }
    }
    file
}

/// The links in a Markdown file that is not an intent file, such as a doc (DOCS-2): hashtags
/// and relative links, so Read can show them. It defines nothing and is never linted.
pub fn doc_links(path: &str, text: &str) -> FileModel {
    let mut file = FileModel {
        path: path.into(),
        kind: FileKind::Other,
        hash: text_hash(text),
        nodes: Vec::new(),
        refs: Vec::new(),
        facts: Facts::default(),
        issues: Vec::new(),
        ignores: Vec::new(),
    };
    let ix = LineIndex::new(text);
    let md = Md::parse(text);
    prose_links(text, &md, &ix, &mut file);
    file
}

/// `<!-- intent: ignore <code> -->` lines: they silence the line below (format-spec §11.12).
fn ignores(text: &str) -> Vec<(u32, Code)> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let Some(start) = line.find("<!-- intent: ignore") else {
            continue;
        };
        let rest = line
            .get(start + "<!-- intent: ignore".len()..)
            .unwrap_or("");
        let body = rest.split("-->").next().unwrap_or("");
        for code in body.split([',', ' ']).filter_map(|c| Code::parse(c.trim())) {
            out.push((u32::try_from(n + 2).unwrap_or(u32::MAX), code));
        }
    }
    out
}

fn whole(text: &str, ix: &LineIndex) -> Option<crate::text::Span> {
    Some(ix.span(0..text.len()))
}

/// Checks the frontmatter: present, closed, valid, with `required` keys and an UPPER-KEBAB id.
fn front_checked<'a>(
    md: &'a Md,
    required: &[&str],
    what: &str,
    file: &mut FileModel,
) -> Option<&'a md::Front> {
    let start = Pos { line: 1, col: 1 };
    let Some(front) = md.front.as_ref() else {
        file.issue(
            Code::Parse,
            start,
            format!(
                "{} {what} file needs frontmatter between --- lines, with {}.",
                if matches!(what, "idea" | "agent") {
                    "An"
                } else {
                    "A"
                },
                required.join(", ")
            ),
            vec![],
        );
        return None;
    };
    if front.unclosed {
        file.issue(
            Code::Parse,
            start,
            "The frontmatter has no closing --- line. Add one after the last key.".into(),
            vec![],
        );
        return None;
    }
    if let Some((msg, pos)) = &front.error {
        file.issue(
            Code::Parse,
            *pos,
            format!("The frontmatter isn't valid YAML ({msg}). Fix the syntax at this line."),
            vec![],
        );
        return None;
    }
    for key in required {
        let present = match front.get(key) {
            Some((FrontValue::Scalar(s), _)) => !s.is_empty(),
            Some((FrontValue::List(l), _)) => !l.is_empty(),
            Some(_) => true,
            None => false,
        };
        if !present {
            file.issue(
                Code::Parse,
                start,
                format!("This {what} file is missing `{key}` in its frontmatter. Add it."),
                vec![],
            );
        }
    }
    if let Some((id, pos)) = front.scalar("id")
        && !ids::is_upper_kebab(id)
    {
        file.issue(
            Code::Parse,
            pos,
            format!(
                "id `{id}` isn't UPPER-KEBAB. Use capitals, digits and dashes, like GROW-ORDERS."
            ),
            vec![],
        );
        return None;
    }
    Some(front)
}

fn other_fields(front: &md::Front, skip: &[&str]) -> BTreeMap<String, String> {
    front
        .entries
        .iter()
        .filter(|(k, _, _)| !skip.contains(&k.as_str()))
        .map(|(k, v, _)| {
            let s = match v {
                FrontValue::Scalar(s) | FrontValue::Other(s) => s.clone(),
                FrontValue::List(l) => l
                    .iter()
                    .map(|(s, _)| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            };
            (k.clone(), s)
        })
        .collect()
}

fn goal(text: &str, md: &Md, ix: &LineIndex, file: &mut FileModel) {
    let Some(front) = front_checked(md, &["id", "metric", "target"], "goal", file) else {
        return;
    };
    let Some((id, _)) = front.scalar("id") else {
        return;
    };
    // A list is two missions, so it is two goals: treated as naming none (VISION-2).
    let mission = front.scalar("mission").filter(|(m, _)| !m.is_empty());
    if let Some((m, pos)) = mission {
        file.refs.push(Ref {
            from: id.into(),
            kind: EdgeKind::Serves,
            target: Target::Mission(m.into()),
            pos,
            written: format!("mission: {m}"),
        });
    }
    file.nodes.push(Node {
        kind: NodeKind::Goal,
        id: id.into(),
        title: md.title().map(|h| h.text.clone()),
        summary: md.summary.clone(),
        file: file.path.clone(),
        span: whole(text, ix),
        data: NodeData::Goal(GoalData {
            mission: mission.map(|(m, _)| m.into()),
            fields: other_fields(front, &["id", "mission"]),
        }),
    });
}

/// An idea (INBOX-1): `id` and `date`, then the words as they were said. `goal` is optional;
/// `became` or `dropped` says how it ended (INBOX-2).
fn idea(text: &str, md: &Md, ix: &LineIndex, file: &mut FileModel) {
    let Some(front) = front_checked(md, &["id", "date"], "idea", file) else {
        return;
    };
    let Some((id, _)) = front.scalar("id") else {
        return;
    };
    let mut link = |key: &str, kind: EdgeKind, target: fn(Id) -> Target| {
        let (v, pos) = front.scalar(key).filter(|(v, _)| !v.is_empty())?;
        file.refs.push(Ref {
            from: id.into(),
            kind,
            target: target(v.into()),
            pos,
            written: format!("{key}: {v}"),
        });
        Some(Id::from(v))
    };
    // A mention, not `serves`: an idea alone doesn't move a goal, so the goal is still orphan.
    let goal = link("goal", EdgeKind::Mentions, Target::Goal);
    let became = link("became", EdgeKind::Became, Target::Feature);
    let dropped = front.scalar("dropped").map(|(v, _)| v.to_owned());
    file.nodes.push(Node {
        kind: NodeKind::Idea,
        id: id.into(),
        title: md.title().map(|h| h.text.clone()),
        summary: None,
        file: file.path.clone(),
        span: whole(text, ix),
        data: NodeData::Idea(IdeaData {
            said: text.get(md.body_start..).unwrap_or("").trim().to_owned(),
            date: front
                .scalar("date")
                .map(|(v, _)| v.to_owned())
                .unwrap_or_default(),
            goal,
            stage: (became.is_none() && dropped.is_none()).then_some(Stage::Idea),
            became,
            dropped,
            fields: other_fields(front, &["id", "date", "goal", "became", "dropped"]),
        }),
    });
}

/// An agent (RUN-7). Only the keys below are known, so a typo can't quietly leave a tool on.
fn agent(text: &str, md: &Md, ix: &LineIndex, file: &mut FileModel) {
    let Some(front) = front_checked(md, &["id", "job"], "agent", file) else {
        return;
    };
    let (Some((id, _)), Some((job, job_at))) = (front.scalar("id"), front.scalar("job")) else {
        return;
    };
    let mut bad = |pos: Pos, message: String| {
        file.issue(Code::BadAgent, pos, message, vec![id.into()]);
    };
    const KEYS: [&str; 8] = [
        "id", "job", "model", "tools", "skills", "servers", "writes", "time",
    ];
    for (k, _, pos) in &front.entries {
        if !KEYS.contains(&k.as_str()) {
            let keys = KEYS.join(", ");
            bad(
                *pos,
                format!("{k} isn't something an agent has. Use {keys}."),
            );
        }
    }
    if !AgentData::JOBS.contains(&job) {
        let jobs = AgentData::JOBS.join(", ");
        bad(job_at, format!("{job} isn't a job. Use one of {jobs}."));
    }
    // `tools: []` turns them all off, which isn't the same as saying nothing.
    let tools = front
        .get("tools")
        .map(|_| front.list("tools").unwrap_or_default());
    for (t, pos) in tools.iter().flatten() {
        if !AgentData::TOOLS.contains(&t.as_str()) {
            let all = AgentData::TOOLS.join(", ");
            bad(
                *pos,
                format!("{t} isn't a tool an agent can have. Use {all}."),
            );
        }
    }
    let seconds = front.scalar("time").and_then(|(t, pos)| {
        let s = AgentData::seconds(t);
        if s.is_none() {
            bad(pos, format!("{t} isn't a time. Write it like 45m or 2h."));
        }
        s
    });
    let names = |l: Vec<(String, Pos)>| l.into_iter().map(|(s, _)| s).collect::<Vec<_>>();
    let says_from = md.title().map_or(md.body_start, |h| h.range.end);
    file.nodes.push(Node {
        kind: NodeKind::Agent,
        id: id.into(),
        title: md.title().map(|h| h.text.clone()),
        summary: None,
        file: file.path.clone(),
        span: whole(text, ix),
        data: NodeData::Agent(AgentData {
            job: job.to_owned(),
            model: front.scalar("model").map(|(m, _)| m.to_owned()),
            tools: tools.map(names),
            writes: front.list("writes").map(names).unwrap_or_default(),
            // As with tools, `skills: []` isn't the same as saying nothing.
            skills: front
                .get("skills")
                .map(|_| front.list("skills").map(names).unwrap_or_default()),
            servers: front.list("servers").map(names).unwrap_or_default(),
            seconds,
            says: text.get(says_from..).unwrap_or("").trim().to_owned(),
        }),
    });
}

/// The line `plumb migrate` puts in a vision nobody has written yet (VISION-4).
pub const UNWRITTEN: &str = "<!-- intent: unwritten -->";

/// `vision.md` (VISION-1): the vision is the paragraph after the title, `## Missions` lists
/// bold IDs with the most important first, and `## Not doing` what the product won't do.
fn vision(text: &str, md: &Md, ix: &LineIndex, file: &mut FileModel) {
    let mut missions: Vec<Node> = Vec::new();
    for item in md.items_in("missions") {
        let (line, at) = md::item_line(text, item);
        let Some((label, label_at, rest, _)) = md::bold_label(&line, at) else {
            continue;
        };
        if !ids::is_upper_kebab(&label) {
            file.issue(
                Code::Parse,
                ix.pos(label_at),
                format!(
                    "**{label}** isn't a valid mission ID. Use UPPER-KEBAB, like MISSION-TRUST."
                ),
                vec![],
            );
            continue;
        }
        missions.push(Node {
            kind: NodeKind::Mission,
            id: label.as_str().into(),
            title: None,
            summary: None,
            file: file.path.clone(),
            span: Some(ix.span(item.range.clone())),
            data: NodeData::Mission(MissionData {
                text: rest,
                order: u32::try_from(missions.len() + 1).unwrap_or(u32::MAX),
            }),
        });
    }
    let not_doing = md
        .items_in("not doing")
        .map(|i| md::item_line(text, i).0)
        .collect();
    file.nodes.push(Node {
        kind: NodeKind::Vision,
        id: file.path.clone(),
        title: md.title().map(|h| h.text.clone()),
        summary: md.summary.clone(),
        file: file.path.clone(),
        span: whole(text, ix),
        data: NodeData::Vision(VisionData {
            missions: missions.iter().map(|n| n.id.clone()).collect(),
            not_doing,
            unwritten: text.contains(UNWRITTEN) || md.summary.is_none(),
        }),
    });
    file.nodes.extend(missions);
}

/// A decision record (format-spec §2): `id`, `decided_by` and `date` in the frontmatter,
/// then `## Question`, `## Options` (a list) and `## Choice`. No choice: still open.
fn decision(text: &str, md: &Md, ix: &LineIndex, file: &mut FileModel) {
    let Some(front) = front_checked(md, &["id"], "decision", file) else {
        return;
    };
    let Some((id, _)) = front.scalar("id") else {
        return;
    };
    let body = |name: &str| {
        md.section(text, name)
            .map(|(_, b)| b.to_owned())
            .filter(|b| !b.is_empty())
    };
    let options = md
        .items_in("options")
        .map(|i| md::item_line(text, i).0)
        .collect();
    file.nodes.push(Node {
        kind: NodeKind::Decision,
        id: id.into(),
        title: md.title().map(|h| h.text.clone()),
        summary: md.summary.clone(),
        file: file.path.clone(),
        span: whole(text, ix),
        data: NodeData::Decision(DecisionData {
            question: body("question"),
            options,
            choice: body("choice"),
            decided_by: front.scalar("decided_by").map(|(v, _)| v.to_owned()),
            date: front.scalar("date").map(|(v, _)| v.to_owned()),
        }),
    });
}

fn feature(text: &str, md: &Md, ix: &LineIndex, file: &mut FileModel) {
    let front = front_checked(md, &["id", "goals"], "feature", file);
    let feature_id: Id = front
        .and_then(|f| f.scalar("id"))
        .map_or_else(|| "".into(), |(id, _)| id.into());
    if let Some(front) = front
        && !feature_id.is_empty()
    {
        let goals = front.list("goals").unwrap_or_default();
        for (w, pos) in &goals {
            file.refs.push(Ref {
                from: feature_id.clone(),
                kind: EdgeKind::Serves,
                target: Target::Id(w.as_str().into()),
                pos: *pos,
                written: format!("goals: {w}"),
            });
        }
        // `needs: CHECKOUT` without brackets is one feature.
        let needs = front.list("needs").unwrap_or_default();
        for (n, pos) in &needs {
            file.refs.push(Ref {
                from: feature_id.clone(),
                kind: EdgeKind::Needs,
                target: Target::Feature(n.as_str().into()),
                pos: *pos,
                written: format!("needs: {n}"),
            });
        }
        let journey = front.scalar("journey").map(|(j, pos)| {
            file.refs.push(Ref {
                from: feature_id.clone(),
                kind: EdgeKind::Mentions,
                target: Target::Journey(j.into()),
                pos,
                written: format!("journey: {j}"),
            });
            Id::from(j)
        });
        file.nodes.push(Node {
            kind: NodeKind::Feature,
            id: feature_id.clone(),
            title: md.title().map(|h| h.text.clone()),
            summary: md.summary.clone(),
            file: file.path.clone(),
            span: whole(text, ix),
            data: NodeData::Feature(FeatureData {
                goals: goals.iter().map(|(w, _)| w.as_str().into()).collect(),
                needs: needs.iter().map(|(n, _)| n.as_str().into()).collect(),
                journey,
                milestone: front.scalar("milestone").map(|(m, _)| m.to_owned()),
                fields: other_fields(front, &["id", "goals", "needs", "journey", "milestone"]),
                ..FeatureData::default()
            }),
        });
    }
    for section in ["specs", "retired"] {
        let retired = section == "retired";
        let items: Vec<_> = md.items_in(section).cloned().collect();
        for item in &items {
            spec(text, md, ix, item, &feature_id, retired, file);
        }
    }
    // Whats without their own `Milestone:` ship with their feature.
    let feature_milestone = md
        .front
        .as_ref()
        .and_then(|f| f.scalar("milestone"))
        .map(|(m, _)| m.to_owned());
    for n in &mut file.nodes {
        if let NodeData::Spec(w) = &mut n.data
            && w.milestone.is_none()
        {
            w.milestone.clone_from(&feature_milestone);
        }
    }
}

fn spec(
    text: &str,
    md: &Md,
    ix: &LineIndex,
    item: &md::Item,
    feature_id: &Id,
    retired: bool,
    file: &mut FileModel,
) {
    let (line, at) = md::item_line(text, item);
    let Some((label, label_at, rest, rest_at)) = md::bold_label(&line, at) else {
        return; // not a what: prose in the list
    };
    if !ids::is_what_id(&label) {
        file.issue(
            Code::Parse,
            ix.pos(label_at),
            format!("**{label}** isn't a valid spec ID. Use PREFIX-NUMBER, like CHECKOUT-7."),
            vec![],
        );
        return;
    }
    let id: Id = label.as_str().into();
    let mut data = SpecData {
        feature: feature_id.clone(),
        text: rest.clone(),
        retired,
        status: "".into(),
        ..SpecData::default()
    };
    let mut facts = WhatFacts {
        id: id.clone(),
        retired,
        seen_by: None,
        text: rest,
        text_pos: ix.pos(rest_at),
        done_when: None,
        has_check: false,
        pos: ix.pos(item.range.start),
    };
    for child in md.children(item) {
        let (l, a) = md::item_line(text, child);
        let Some((key, value, value_at)) = md::field(&l, a) else {
            continue; // a prose note
        };
        let lower = key.to_ascii_lowercase();
        let list = |kind: EdgeKind, target: fn(Id) -> Target| -> Vec<Ref> {
            md::split_list(&value, value_at, ',')
                .into_iter()
                .map(|(v, off)| Ref {
                    from: id.clone(),
                    kind,
                    target: target(v.as_str().into()),
                    pos: ix.pos(off),
                    written: format!("{key}: {v}"),
                })
                .collect()
        };
        match lower.as_str() {
            "done when" => {
                data.done_when = Some(value.clone());
                facts.done_when = Some((value, ix.pos(value_at)));
            }
            "checked by" => {
                facts.has_check = true;
                match Check::parse(&value) {
                    Some(c) => data.checks.push(c),
                    None => file.issue(
                        Code::BadCheck,
                        ix.pos(value_at),
                        format!("{id} has a check that can't be read: \"{value}\". Write `test NAME`, `command LINE`, `shot NAME` or `hand: WHO`."),
                        vec![id.clone()],
                    ),
                }
            }
            "clashes" => file.refs.extend(list(EdgeKind::Clashes, Target::Id)),
            "needs" => file.refs.extend(list(EdgeKind::Needs, Target::Id)),
            "follows" => file.refs.extend(list(EdgeKind::Follows, Target::Id)),
            "design" => file.refs.extend(list(EdgeKind::Design, Target::Design)),
            "decided by" => file.refs.extend(list(EdgeKind::Decided, Target::Id)),
            "seen by" => facts.seen_by = Some(value.to_ascii_lowercase()),
            "milestone" => data.milestone = Some(value),
            "retired" => {
                data.fields.insert(key, value);
            }
            _ => {
                data.fields.insert(key, value);
            }
        }
    }
    if !feature_id.is_empty() {
        file.refs.push(Ref {
            from: feature_id.clone(),
            kind: EdgeKind::Contains,
            target: Target::Id(id.clone()),
            pos: ix.pos(item.range.start),
            written: String::new(),
        });
    }
    file.facts.whats.push(facts);
    file.nodes.push(Node {
        kind: NodeKind::Spec,
        id,
        title: None,
        summary: None,
        file: file.path.clone(),
        span: Some(ix.span(item.range.clone())),
        data: NodeData::Spec(data),
    });
}

/// The node a link at `offset` comes from: the innermost node whose span holds it, else the
/// file's main node, else the file path.
fn owner_at(file: &FileModel, offset: usize) -> Id {
    let inner = file
        .nodes
        .iter()
        .filter(|n| {
            n.span
                .is_some_and(|s| s.range().contains(&offset) && s.start > 0)
        })
        .min_by_key(|n| n.span.map_or(u32::MAX, |s| s.end - s.start));
    inner
        .or_else(|| {
            file.nodes
                .first()
                .filter(|n| n.span.is_some_and(|s| s.start == 0))
        })
        .map_or_else(|| file.path.clone(), |n| n.id.clone())
}

/// Hashtags and Markdown links anywhere in the prose.
fn prose_links(text: &str, md: &Md, ix: &LineIndex, file: &mut FileModel) {
    for run in &md.texts {
        for tag in ids::hashtags(text, run.clone()) {
            let from = owner_at(file, tag.at);
            file.refs.push(hashtag_ref(from, tag, ix));
        }
    }
    for (dest, range) in &md.links {
        if dest.is_empty()
            || dest.starts_with('#')
            || dest.starts_with('/')
            || dest.contains("://")
            || dest.starts_with("mailto:")
        {
            continue;
        }
        let from = owner_at(file, range.start);
        file.refs.push(Ref {
            from,
            kind: EdgeKind::Links,
            target: Target::Doc(resolve_relative(&file.path, dest)),
            pos: ix.pos(range.start),
            written: format!("({dest})"),
        });
    }
}

fn hashtag_ref(from: Id, tag: ids::Hashtag, ix: &LineIndex) -> Ref {
    let name: Id = tag.name.as_str().into();
    let (target, written) = match tag.kind {
        TagKind::Id => (Target::Id(name), format!("#{}", tag.name)),
        TagKind::SoftId => (Target::SoftId(name), format!("#{}", tag.name)),
        TagKind::Design => (Target::Design(name), format!("#design/{}", tag.name)),
        TagKind::Journey => (Target::Journey(name), format!("#{}", tag.name)),
    };
    Ref {
        from,
        kind: EdgeKind::Mentions,
        target,
        pos: ix.pos(tag.at),
        written,
    }
}

/// Resolves a relative link from `from_file` to a repo-relative path. The `#fragment` and
/// `?query` are dropped. `Err` when the link climbs out of the repo.
pub fn resolve_relative(from_file: &str, dest: &str) -> Result<String, String> {
    let path = dest.split(['#', '?']).next().unwrap_or("");
    let mut parts: Vec<&str> = from_file.split('/').collect();
    parts.pop(); // the file name
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err(dest.to_owned());
                }
            }
            s => parts.push(s),
        }
    }
    Ok(parts.join("/"))
}

fn html_file(text: &str, ix: &LineIndex, config: &Config, file: &mut FileModel) {
    let toks = html::scan(text);
    let header = html::header(&toks);
    let stem = file
        .path
        .rsplit('/')
        .next()
        .and_then(|f| f.strip_suffix(".html"))
        .unwrap_or("")
        .to_owned();
    let title = html::title(text, &toks);

    let mut states = Vec::new();
    let mut components: Vec<Id> = Vec::new();
    let node_id: Id = if file.kind == FileKind::Component {
        let tag = header
            .as_ref()
            .and_then(|(_, pairs)| {
                pairs
                    .iter()
                    .find(|(k, _)| k == "tag")
                    .map(|(_, v)| v.clone())
            })
            .unwrap_or_else(|| format!("{}{stem}", config.component_prefix));
        tag.as_str().into()
    } else {
        stem.as_str().into()
    };

    for tok in &toks {
        let Tok::Start { name, at, attrs } = tok else {
            continue;
        };
        if name.starts_with(&config.component_prefix)
            && file.kind == FileKind::Design
            && !components.iter().any(|c| &**c == name.as_str())
        {
            components.push(name.as_str().into());
            file.refs.push(Ref {
                from: node_id.clone(),
                kind: EdgeKind::Uses,
                target: Target::Component(name.as_str().into()),
                pos: ix.pos(*at),
                written: format!("<{name}>"),
            });
        }
        let Some(state) = attrs.iter().find(|a| a.name == "data-state") else {
            continue;
        };
        let mut st = DesignState {
            name: state.value.clone(),
            line: ix.pos(*at).line,
            ..DesignState::default()
        };
        for a in attrs {
            let (kind, list) = match a.name.as_str() {
                "data-spec" => (EdgeKind::Shows, &mut st.specs),
                "data-rule" => (EdgeKind::Applies, &mut st.rules),
                _ => continue,
            };
            for (v, off) in md::split_list(&a.value.replace(['\t', '\n'], " "), a.value_at, ' ') {
                list.push(v.as_str().into());
                if kind == EdgeKind::Shows {
                    file.facts.links_specs = true;
                }
                file.refs.push(Ref {
                    from: node_id.clone(),
                    kind,
                    target: Target::Id(v.as_str().into()),
                    pos: ix.pos(off),
                    written: format!("{}=\"{v}\"", a.name),
                });
            }
        }
        states.push(st);
    }

    for tok in &toks {
        if let Tok::Text { range } = tok {
            for tag in ids::hashtags(text, range.clone()) {
                file.refs.push(hashtag_ref(node_id.clone(), tag, ix));
            }
        }
    }

    let data = if file.kind == FileKind::Component {
        NodeData::Component(ComponentData {
            variants: states.into_iter().map(|s| s.name).collect(),
        })
    } else {
        let short_id = header
            .and_then(|(_, pairs)| pairs.into_iter().find(|(k, _)| k == "id").map(|(_, v)| v));
        NodeData::Design(DesignData {
            short_id,
            states,
            components,
        })
    };
    file.nodes.push(Node {
        kind: if file.kind == FileKind::Component {
            NodeKind::Component
        } else {
            NodeKind::Design
        },
        id: node_id,
        title,
        summary: None,
        file: file.path.clone(),
        span: whole(text, ix),
        data,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds() {
        let k = |p| FileKind::of(p, "intent");
        assert_eq!(k("intent/goals/a.md"), FileKind::Goal);
        assert_eq!(k("intent/features/a.md"), FileKind::Feature);
        assert_eq!(k("intent/_foundation/status.md"), FileKind::Ledger);
        assert_eq!(k("intent/designs/x.html"), FileKind::Design);
        assert_eq!(k("intent/designs/system/x.html"), FileKind::Component);
        assert_eq!(k("intent/designs/system/tokens.css"), FileKind::Other);
        assert_eq!(k("intent/features/sub/a.md"), FileKind::Other);
        assert_eq!(k("docs/a.md"), FileKind::Other);
    }

    #[test]
    fn relative_links() {
        assert_eq!(
            resolve_relative("intent/features/checkout.md", "../../docs/billing.md#x"),
            Ok("docs/billing.md".into())
        );
        assert!(resolve_relative("intent/a.md", "../../x.md").is_err());
    }

    #[test]
    fn ignore_comments_silence_the_next_line() {
        let t = "a\n<!-- intent: ignore says-how -->\n- **X-1** Uses Redis.\n";
        assert_eq!(ignores(t), vec![(3, Code::SaysHow)]);
    }

    const FEATURE: &str = "---\nid: CHECKOUT\ngoals: [GROW]\njourney: checkout\n---\n\n# Checkout\n\nPay quickly.\n\n## Specs\n\n- **CHECKOUT-1** Pay with a card.\n  - Done when: a receipt arrives.\n  - Clashes: REF-2, REF-3\n  - Seen by: Customer\n  - Colour: blue\n- **checkout-x** Bad ID.\n\n## Retired\n\n- **CHECKOUT-0** Old.\n  - Retired: 2026-01-01, replaced.\n\n## Not doing\n\nRefunds, see [Billing](../../docs/billing.md) and #RULE-REFUND.\n";

    #[test]
    fn feature_file() {
        let f = parse_file("intent/features/checkout.md", FEATURE, &Config::default());
        let ids: Vec<&str> = f.nodes.iter().map(|n| &*n.id).collect();
        assert_eq!(ids, ["CHECKOUT", "CHECKOUT-1", "CHECKOUT-0"]);
        assert_eq!(f.issues.len(), 1, "{:?}", f.issues);
        assert_eq!(f.issues[0].code, Code::Parse);
        let clashes: Vec<_> = f
            .refs
            .iter()
            .filter(|r| r.kind == EdgeKind::Clashes)
            .collect();
        assert_eq!(clashes.len(), 2);
        assert_eq!(clashes[1].pos, Pos { line: 15, col: 21 });
        let w = &f.facts.whats[0];
        assert_eq!(w.seen_by.as_deref(), Some("customer"));
        assert!(f.facts.whats[1].retired);
        let NodeData::Spec(d) = &f.nodes[1].data else {
            panic!()
        };
        assert_eq!(d.fields.get("Colour").map(String::as_str), Some("blue"));
        let serves = f.refs.iter().find(|r| r.kind == EdgeKind::Serves).unwrap();
        assert_eq!(serves.pos, Pos { line: 3, col: 9 });
        let link = f.refs.iter().find(|r| r.kind == EdgeKind::Links).unwrap();
        assert_eq!(link.target, Target::Doc(Ok("docs/billing.md".into())));
        assert_eq!(&*link.from, "CHECKOUT");
        assert!(
            f.refs
                .iter()
                .any(|r| r.target == Target::Id("RULE-REFUND".into()))
        );
    }
}
