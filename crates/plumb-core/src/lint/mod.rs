//! One function per lint code (format-spec §7). `parse`, `duplicate-id` and `broken-link`
//! come from parsing and linking; the rest are here. Each issue's message says what to do.

use std::collections::{BTreeMap, HashSet, VecDeque};

use crate::file::{FileKind, WhatFacts};
use crate::foundation;
use crate::ids;
use crate::link::{Ctx, issue};
use crate::model::{Code, Edge, EdgeKind, Id, Issue, NodeData, NodeKind, RelPath};
use crate::text::Pos;

pub fn run(ctx: &Ctx) -> Vec<Issue> {
    let mut out = Vec::new();
    clash(ctx, &mut out);
    missing_done_when(ctx, &mut out);
    no_check(ctx, &mut out);
    needs_design(ctx, &mut out);
    says_how(ctx, &mut out);
    orphan_design(ctx, &mut out);
    orphan_goal(ctx, &mut out);
    open_decision(ctx, &mut out);
    vision(ctx, &mut out);
    source_changed(ctx, &mut out);
    ledger(ctx, &mut out);
    retired_linked(ctx, &mut out);
    needs_later(ctx, &mut out);
    needs_circle(ctx, &mut out);
    unfollowed_rule(ctx, &mut out);
    out
}

const FILE_START: Pos = Pos { line: 1, col: 1 };

/// Every what with the file it is in.
fn whats<'a>(ctx: &'a Ctx) -> impl Iterator<Item = (&'a RelPath, &'a WhatFacts)> + 'a {
    ctx.files
        .values()
        .flat_map(|f| f.facts.whats.iter().map(move |w| (&f.path, w)))
}

fn status_of<'a>(ctx: &'a Ctx, id: &str) -> Option<&'a str> {
    match &ctx.node(id)?.data {
        NodeData::Spec(w) => Some(&w.status),
        _ => None,
    }
}

/// Not under `## Retired` and not at a status named `retired` (format-spec §11.7).
fn is_active(ctx: &Ctx, id: &str) -> bool {
    match ctx.node(id).map(|n| &n.data) {
        Some(NodeData::Spec(w)) => !w.retired && &*w.status != "retired",
        _ => false,
    }
}

/// A what's own facts decide first, so a retired copy of a duplicate ID stays retired.
fn is_active_what(ctx: &Ctx, w: &WhatFacts) -> bool {
    !w.retired && is_active(ctx, &w.id)
}

fn is_retired_what(ctx: &Ctx, id: &str) -> bool {
    matches!(ctx.node(id).map(|n| &n.data), Some(NodeData::Spec(w)) if w.retired || &*w.status == "retired")
}

fn clash(ctx: &Ctx, out: &mut Vec<Issue>) {
    let agreed = ctx.status_index("agreed").unwrap_or(1);
    let agreed_or_later = |id: &str| {
        is_active(ctx, id)
            && status_of(ctx, id)
                .and_then(|s| ctx.status_index(s))
                .is_some_and(|i| i >= agreed)
    };
    for e in ctx.edges.iter().filter(|e| e.kind == EdgeKind::Clashes) {
        if agreed_or_later(&e.from) && agreed_or_later(&e.to) {
            out.push(issue(
                Code::Clash,
                e.file.as_ref().unwrap_or(&e.from),
                e.at.unwrap_or(FILE_START),
                format!(
                    "{} clashes with {}, and both are agreed or later. One of them must change.",
                    e.from, e.to
                ),
                vec![e.from.clone(), e.to.clone()],
            ));
        }
    }
}

fn missing_done_when(ctx: &Ctx, out: &mut Vec<Issue>) {
    for (file, w) in whats(ctx) {
        if w.done_when.is_none() && is_active_what(ctx, w) {
            out.push(issue(
                Code::MissingDoneWhen,
                file,
                w.pos,
                format!("{} has no Done when.", w.id),
                vec![w.id.clone()],
            ));
        }
    }
}

/// CHECKED-2: agreed and not yet built, so it could be picked up for building, with nothing
/// that says how it will be proven.
fn no_check(ctx: &Ctx, out: &mut Vec<Issue>) {
    let agreed = ctx.status_index("agreed").unwrap_or(1);
    let built = ctx.status_index("built").unwrap_or(agreed + 1);
    for (file, w) in whats(ctx) {
        let waiting = status_of(ctx, &w.id)
            .and_then(|s| ctx.status_index(s))
            .is_some_and(|i| (agreed..built).contains(&i));
        if waiting && !w.has_check && is_active_what(ctx, w) {
            out.push(issue(
                Code::NoCheck,
                file,
                w.pos,
                format!(
                    "{} is agreed but doesn't say how it will be checked. Add `Checked by:` before anyone builds it.",
                    w.id
                ),
                vec![w.id.clone()],
            ));
        }
    }
}

fn needs_design(ctx: &Ctx, out: &mut Vec<Issue>) {
    let shown: HashSet<&Id> = ctx
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::Shows)
        .map(|e| &e.to)
        .collect();
    let has_design_line: HashSet<&Id> = ctx
        .files
        .values()
        .flat_map(|f| f.refs.iter())
        .filter(|r| r.kind == EdgeKind::Design)
        .map(|r| &r.from)
        .collect();
    for (file, w) in whats(ctx) {
        if w.seen_by.as_deref() == Some("customer")
            && is_active_what(ctx, w)
            && !shown.contains(&w.id)
            && !has_design_line.contains(&w.id)
        {
            out.push(issue(
                Code::NeedsDesign,
                file,
                w.pos,
                format!("{} is seen by customers but has no Design.", w.id),
                vec![w.id.clone()],
            ));
        }
    }
}

fn says_how(ctx: &Ctx, out: &mut Vec<Issue>) {
    // A repo's own lists replace the built-in starter list (format-spec §11.21).
    let own: Vec<&Vec<String>> = ctx
        .files
        .values()
        .filter(|f| f.kind == FileKind::Glossary)
        .filter_map(|f| f.facts.how_words.as_ref())
        .collect();
    let words: Vec<&str> = if own.is_empty() {
        foundation::DEFAULT_HOW_WORDS.to_vec()
    } else {
        own.into_iter().flatten().map(String::as_str).collect()
    };
    if words.is_empty() {
        return;
    }
    for (file, w) in whats(ctx) {
        if !is_active_what(ctx, w) {
            continue;
        }
        let fields = std::iter::once((w.text.as_str(), w.text_pos))
            .chain(w.done_when.as_ref().map(|(t, p)| (t.as_str(), *p)));
        for (text, start) in fields {
            // The first word in list order that appears (format-spec §11.1).
            let Some((at, word)) = words
                .iter()
                .find_map(|word| ids::find_word_ci(text, word).map(|at| (at, *word)))
            else {
                continue;
            };
            let found = text.get(at..at + word.len()).unwrap_or(word);
            let col = start.col
                + u32::try_from(text.get(..at).map_or(0, |s| s.chars().count())).unwrap_or(0);
            out.push(issue(
                Code::SaysHow,
                file,
                Pos { line: start.line, col },
                format!(
                    "{} says how, not what a user gets (\"{found}\"). Rewrite it as an outcome a user would notice, or move the detail to ## Notes.",
                    w.id
                ),
                vec![w.id.clone()],
            ));
        }
    }
}

fn orphan_design(ctx: &Ctx, out: &mut Vec<Issue>) {
    let linked: HashSet<&Id> = ctx
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::Design)
        .map(|e| &e.to)
        .collect();
    for n in ctx.nodes.iter().filter(|n| n.kind == NodeKind::Design) {
        let shows_specs = ctx.files.get(&n.file).is_some_and(|f| f.facts.links_specs);
        if !linked.contains(&n.id) && !shows_specs {
            out.push(issue(
                Code::OrphanDesign,
                &n.file,
                FILE_START,
                "No spec links to this design (no Design: line and no data-spec).".into(),
                vec![],
            ));
        }
    }
}

/// DECIDE-3: a decision with no choice yet, so the question isn't forgotten.
fn open_decision(ctx: &Ctx, out: &mut Vec<Issue>) {
    for n in ctx.nodes {
        let NodeData::Decision(d) = &n.data else {
            continue;
        };
        if d.is_open() {
            let waiting = ctx
                .edges
                .iter()
                .filter(|e| e.kind == EdgeKind::Decided && e.to == n.id)
                .count();
            let tail = match waiting {
                0 => String::new(),
                1 => " 1 spec waits on it.".to_owned(),
                k => format!(" {k} specs wait on it."),
            };
            out.push(issue(
                Code::OpenDecision,
                &n.file,
                FILE_START,
                format!("{} is still open: it has no ## Choice.{tail}", n.id),
                vec![n.id.clone()],
            ));
        }
    }
}

fn orphan_goal(ctx: &Ctx, out: &mut Vec<Issue>) {
    let served: HashSet<&Id> = ctx
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::Serves)
        .map(|e| &e.to)
        .collect();
    for n in ctx.nodes.iter().filter(|n| n.kind == NodeKind::Goal) {
        if !served.contains(&n.id) {
            out.push(issue(
                Code::OrphanGoal,
                &n.file,
                FILE_START,
                format!("No feature lists {} in its goals:.", n.id),
                vec![n.id.clone()],
            ));
        }
    }
}

/// VISION-2, VISION-3, VISION-4: there is a vision a person wrote, every goal names one of its
/// missions, and every mission has a goal.
fn vision(ctx: &Ctx, out: &mut Vec<Issue>) {
    let root = &ctx.config.root;
    let Some(v) = ctx.nodes.iter().find(|n| n.kind == NodeKind::Vision) else {
        // Reported once, at the first goal or feature, whatever else is missing because of it.
        if let Some(f) = ctx
            .files
            .values()
            .filter(|f| matches!(f.kind, FileKind::Goal | FileKind::Feature))
            .min_by_key(|f| (f.kind != FileKind::Goal, f.path.clone()))
        {
            out.push(issue(
                Code::NoVision,
                &f.path,
                FILE_START,
                format!("This repo has no {root}/vision.md, so nothing says which goals matter most. Run `plumb migrate` to add one."),
                vec![],
            ));
        }
        return;
    };
    if let NodeData::Vision(d) = &v.data
        && d.unwritten
    {
        out.push(issue(
            Code::UnwrittenVision,
            &v.file,
            FILE_START,
            "The vision isn't written yet. Write what the product is for and its missions, then remove the `intent: unwritten` line.".into(),
            vec![],
        ));
    }
    for n in ctx.nodes {
        if let NodeData::Goal(g) = &n.data
            && g.mission.is_none()
        {
            out.push(issue(
                Code::NoMission,
                &n.file,
                FILE_START,
                format!(
                    "{} names no mission. Add `mission:` with the one mission it serves.",
                    n.id
                ),
                vec![n.id.clone()],
            ));
        }
    }
    let served: HashSet<&Id> = ctx
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::Serves)
        .map(|e| &e.to)
        .collect();
    for n in ctx.nodes.iter().filter(|n| n.kind == NodeKind::Mission) {
        if !served.contains(&n.id) {
            out.push(issue(
                Code::OrphanMission,
                &n.file,
                n.span.map_or(FILE_START, |s| s.pos()),
                format!(
                    "No goal serves {}. Add a goal with `mission: {}`, or drop the mission.",
                    n.id, n.id
                ),
                vec![n.id.clone()],
            ));
        }
    }
}

fn source_changed(ctx: &Ctx, out: &mut Vec<Issue>) {
    for f in ctx.files.values() {
        for s in &f.facts.rule_sources {
            let Some(doc) = ctx.docs.text(&s.path) else {
                continue; // missing doc: already a broken-link
            };
            let section = if s.fragment.is_empty() {
                Some(doc.trim())
            } else {
                foundation::source_section(doc, &s.fragment)
            };
            let Some(section) = section else {
                out.push(issue(
                    Code::BrokenLink,
                    &f.path,
                    s.value_pos,
                    format!(
                        "Source: {}#{} points to a heading that doesn't exist in {}.",
                        s.path, s.fragment, s.path
                    ),
                    vec![s.rule.clone()],
                ));
                continue;
            };
            let now = foundation::short_hash(section);
            let source = if s.fragment.is_empty() {
                s.path.clone()
            } else {
                format!("{}#{}", s.path, s.fragment)
            };
            match (&s.hash, s.hash_key_pos) {
                (Some(h), Some(pos)) if *h != now => out.push(issue(
                    Code::SourceChanged,
                    &f.path,
                    pos,
                    format!(
                        "{source} changed since {} was checked (now {now}, rule says {h}). The rule may no longer match its source.",
                        s.rule
                    ),
                    vec![s.rule.clone()],
                )),
                (None, _) => out.push(issue(
                    Code::SourceChanged,
                    &f.path,
                    s.key_pos,
                    format!(
                        "{} has a Source but no Source hash. Check the rule against {source}, then add Source hash: {now}.",
                        s.rule
                    ),
                    vec![s.rule.clone()],
                )),
                _ => {}
            }
        }
    }
}

/// The evidence pattern a status needs: `intent.toml` first, then `statuses.md` up to `(`.
/// A pattern may list alternatives joined by ` or ` (format-spec §11.8).
fn evidence_pattern(ctx: &Ctx, status: &str) -> Option<String> {
    if let Some(p) = ctx.config.evidence.get(status) {
        return Some(p.clone());
    }
    let def = ctx.statuses.iter().find(|s| s.name == status)?;
    let text = def.evidence.as_deref()?;
    let p = text.split('(').next().unwrap_or("").trim();
    (!p.is_empty()).then(|| p.to_owned())
}

/// The alternatives in a pattern: `PR #N or commit SHA` is two.
fn alternatives(pattern: &str) -> impl Iterator<Item = &str> {
    pattern
        .split(" or ")
        .map(str::trim)
        .filter(|a| !a.is_empty())
}

/// `review PR #N` matches `review PR #301`: `#N` is `#` and one or more digits, and `SHA` is
/// a commit hash of 7 to 40 hex digits. A pattern with ` or ` matches if any part does.
pub fn evidence_matches(pattern: &str, evidence: &str) -> bool {
    alternatives(pattern).any(|a| matches_one(a, evidence.trim()))
}

fn matches_one(pattern: &str, evidence: &str) -> bool {
    let mut ev = evidence;
    let mut pat = pattern;
    loop {
        let next = [pat.find("#N"), pat.find("SHA")]
            .into_iter()
            .flatten()
            .min();
        let Some(at) = next else {
            return strip_prefix_ci(ev, pat).is_some_and(str::is_empty);
        };
        let (lit, rest) = pat.split_at(at);
        let Some(after) = strip_prefix_ci(ev, lit) else {
            return false;
        };
        let (taken, ok) = if let Some(r) = rest.strip_prefix("#N") {
            pat = r;
            let Some(digits) = after.strip_prefix('#') else {
                return false;
            };
            let n = digits.bytes().take_while(u8::is_ascii_digit).count();
            (n + 1, n > 0)
        } else {
            pat = rest.get(3..).unwrap_or("");
            let n = after.bytes().take_while(u8::is_ascii_hexdigit).count();
            (n, (7..=40).contains(&n))
        };
        if !ok {
            return false;
        }
        ev = after.get(taken..).unwrap_or("");
    }
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| s.get(prefix.len()..))
        .flatten()
}

fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

fn ledger(ctx: &Ctx, out: &mut Vec<Issue>) {
    let forms: Vec<String> = ctx
        .statuses
        .iter()
        .filter_map(|s| evidence_pattern(ctx, &s.name))
        .flat_map(|p| alternatives(&p).map(str::to_owned).collect::<Vec<_>>())
        .fold(Vec::new(), |mut v, a| {
            if !v.contains(&a) {
                v.push(a);
            }
            v
        });
    for (file, row) in ctx.ledger {
        let id = row.id.clone();
        if ctx.status_index(&row.status).is_none() {
            let names: Vec<&str> = ctx.statuses.iter().map(|s| s.name.as_str()).collect();
            out.push(issue(
                Code::UnknownStatus,
                file,
                row.pos,
                format!(
                    "{id} has status \"{}\", which isn't in statuses.md. Use one of: {}.",
                    row.status,
                    names.join(", ")
                ),
                vec![id.clone()],
            ));
        }
        if !matches!(ctx.node(&id).map(|n| n.kind), Some(NodeKind::Spec)) {
            out.push(issue(
                Code::UnknownStatus,
                file,
                row.pos,
                format!("The ledger has a row for {id}, but no spec has that ID. Fix the ID, or point the row at the renumbered spec."),
                vec![id.clone()],
            ));
            continue;
        }
        let pattern = evidence_pattern(ctx, &row.status);
        let status = &row.status;
        if row.evidence.is_empty() {
            let needs = pattern.as_ref().map_or(String::new(), |p| {
                format!(" {} needs {p}.", capitalised(status))
            });
            out.push(issue(
                Code::NoEvidence,
                file,
                row.pos,
                format!("{id} is marked {status} with no evidence.{needs}"),
                vec![id.clone()],
            ));
            continue;
        }
        if let Some(bad) = row
            .evidence
            .iter()
            .find(|e| !forms.iter().any(|f| evidence_matches(f, e)))
        {
            out.push(issue(
                Code::NoEvidence,
                file,
                row.pos,
                format!(
                    "{id} has evidence \"{bad}\", which isn't a recognised form ({}).",
                    forms.join(", ")
                ),
                vec![id.clone()],
            ));
            continue;
        }
        if let Some(p) = &pattern
            && !row.evidence.iter().any(|e| evidence_matches(p, e))
        {
            out.push(issue(
                Code::NoEvidence,
                file,
                row.pos,
                format!(
                    "{id} is marked {status}, but its evidence ({}) doesn't show it. {} needs {p}.",
                    row.evidence.join(", "),
                    capitalised(status)
                ),
                vec![id.clone()],
            ));
        }
    }
}

fn retired_linked(ctx: &Ctx, out: &mut Vec<Issue>) {
    for e in ctx
        .edges
        .iter()
        .filter(|e| matches!(e.kind, EdgeKind::Needs | EdgeKind::Follows))
    {
        if is_active(ctx, &e.from) && is_retired_what(ctx, &e.to) {
            let verb = if e.kind == EdgeKind::Needs {
                "needs"
            } else {
                "follows"
            };
            out.push(issue(
                Code::RetiredLinked,
                e.file.as_ref().unwrap_or(&e.from),
                e.at.unwrap_or(FILE_START),
                format!(
                    "{} {verb} {}, which is retired. Point it at the spec that replaced {}, or rethink {}.",
                    e.from, e.to, e.to, e.from
                ),
                vec![e.from.clone(), e.to.clone()],
            ));
        }
    }
}

fn milestone_of<'a>(ctx: &'a Ctx, id: &str) -> Option<&'a str> {
    match &ctx.node(id)?.data {
        NodeData::Spec(w) => w.milestone.as_deref(),
        _ => None,
    }
}

/// Milestones sort naturally: digits compare as numbers, so M1 < M1.5 < M2 < M10
/// (format-spec §11.19).
pub fn milestone_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    fn chunks(s: &str) -> Vec<Result<u64, String>> {
        let mut out: Vec<Result<u64, String>> = Vec::new();
        let mut cur = String::new();
        let mut digits = false;
        for c in s.chars() {
            if !cur.is_empty() && c.is_ascii_digit() != digits {
                let done = std::mem::take(&mut cur);
                out.push(if digits {
                    done.parse().map_err(|_| done.clone())
                } else {
                    Err(done.to_lowercase())
                });
            }
            digits = c.is_ascii_digit();
            cur.push(c);
        }
        if !cur.is_empty() {
            out.push(if digits {
                cur.parse().map_err(|_| cur.clone())
            } else {
                Err(cur.to_lowercase())
            });
        }
        out
    }
    let (a, b) = (chunks(a), chunks(b));
    for (x, y) in a.iter().zip(&b) {
        let o = match (x, y) {
            (Ok(x), Ok(y)) => x.cmp(y),
            (Err(x), Err(y)) => x.cmp(y),
            (Ok(_), Err(_)) => std::cmp::Ordering::Less,
            (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
        };
        if o.is_ne() {
            return o;
        }
    }
    a.len().cmp(&b.len())
}

fn needs_later(ctx: &Ctx, out: &mut Vec<Issue>) {
    for e in ctx.edges.iter().filter(|e| e.kind == EdgeKind::Needs) {
        let (Some(mine), Some(theirs)) = (milestone_of(ctx, &e.from), milestone_of(ctx, &e.to))
        else {
            continue;
        };
        if is_active(ctx, &e.from) && milestone_cmp(theirs, mine).is_gt() {
            out.push(issue(
                Code::NeedsLater,
                e.file.as_ref().unwrap_or(&e.from),
                e.at.unwrap_or(FILE_START),
                format!(
                    "{} ships in {mine} but needs {}, which ships in {theirs}. Move one of them, or drop the need.",
                    e.from, e.to
                ),
                vec![e.from.clone(), e.to.clone()],
            ));
        }
    }
}

/// STAGES-1: features that need each other in a circle can never start. One issue per circle,
/// at the `needs:` of its first feature in file order.
fn needs_circle(ctx: &Ctx, out: &mut Vec<Issue>) {
    let mut needs: BTreeMap<&Id, Vec<&Edge>> = BTreeMap::new();
    for e in ctx.edges.iter().filter(|e| e.kind == EdgeKind::Needs) {
        if ctx
            .node(&e.from)
            .is_some_and(|n| n.kind == NodeKind::Feature)
        {
            needs.entry(&e.from).or_default().push(e);
        }
    }
    let mut reported: HashSet<&Id> = HashSet::new();
    for first in ctx.nodes.iter().filter(|n| n.kind == NodeKind::Feature) {
        if reported.contains(&first.id) {
            continue;
        }
        // The shortest way from this feature back to itself, breadth first.
        let mut came: BTreeMap<&Id, &Edge> = BTreeMap::new();
        let mut todo: VecDeque<&Id> = VecDeque::from([&first.id]);
        let mut seen: HashSet<&Id> = HashSet::new();
        while let Some(at) = todo.pop_front() {
            for e in needs.get(at).into_iter().flatten() {
                if seen.insert(&e.to) {
                    came.insert(&e.to, e);
                    todo.push_back(&e.to);
                }
            }
        }
        if !came.contains_key(&first.id) {
            continue;
        }
        let mut ids: Vec<Id> = Vec::new();
        let mut start: Option<&Edge> = None;
        let mut at = &first.id;
        while let Some(e) = came.get(at) {
            ids.push(e.from.clone());
            start = Some(e);
            at = &e.from;
            if *at == first.id {
                break;
            }
        }
        ids.reverse();
        let round: Vec<&str> = ids
            .iter()
            .map(|i| &**i)
            .chain(std::iter::once(&*first.id))
            .collect();
        out.push(issue(
            Code::NeedsCircle,
            &first.file,
            start.and_then(|e| e.at).unwrap_or(FILE_START),
            format!(
                "These features need each other in a circle, so none can start: {}. Drop one need.",
                round.join(" → ")
            ),
            ids.clone(),
        ));
        for n in ctx.nodes {
            if ids.contains(&n.id) {
                reported.insert(&n.id);
            }
        }
    }
}

/// A rule that no what follows and no design applies (off unless `[lint]` turns it on).
fn unfollowed_rule(ctx: &Ctx, out: &mut Vec<Issue>) {
    let followed: HashSet<&Id> = ctx
        .edges
        .iter()
        .filter(|e| matches!(e.kind, EdgeKind::Follows | EdgeKind::Applies))
        .map(|e| &e.to)
        .collect();
    for n in ctx.nodes.iter().filter(|n| n.kind == NodeKind::Rule) {
        if !followed.contains(&n.id) {
            out.push(issue(
                Code::UnfollowedRule,
                &n.file,
                n.span.map_or(FILE_START, |s| Pos {
                    line: s.line,
                    col: s.col,
                }),
                format!(
                    "No spec follows {} and no design applies it. Add `Follows: {}` to the specs it constrains, or drop the rule.",
                    n.id, n.id
                ),
                vec![n.id.clone()],
            ));
        }
    }
}

#[cfg(test)]
mod tests;
