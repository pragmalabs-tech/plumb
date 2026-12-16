//! Where each feature is (STAGES-2) and which one to build next (STAGES-3). Both come from the
//! files, so the app, the command line and every agent give the same answer.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::file::StatusDef;
use crate::model::{Edge, EdgeKind, Graph, Id, Issue, Node, NodeData, Severity, Stage, Wait};

struct Spec {
    feature: Id,
    agreed: bool,
    built: bool,
}

/// Where a spec counts as agreed and as built, in the order of the repo's statuses.
fn marks(statuses: &[StatusDef]) -> (usize, usize) {
    let index = |name: &str| statuses.iter().position(|s| s.name == name);
    let agreed = index("agreed").unwrap_or(1);
    (agreed, index("built").unwrap_or(agreed + 1))
}

/// Whether a spec with this status is built, as its feature's stage counts it.
pub(crate) fn is_built(statuses: &[StatusDef], status: &str) -> bool {
    let at = statuses.iter().position(|s| s.name == status).unwrap_or(0);
    at >= marks(statuses).1
}

/// Sets every feature's `stage` and `waits_for`. Runs last, because an error on a spec that
/// isn't built yet holds its feature back.
pub(crate) fn fill(nodes: &mut [Node], edges: &[Edge], issues: &[Issue], statuses: &[StatusDef]) {
    let index = |name: &str| statuses.iter().position(|s| s.name == name);
    let (agreed, built) = marks(statuses);

    let mut specs: BTreeMap<Id, Spec> = BTreeMap::new();
    let mut with_specs: BTreeSet<Id> = BTreeSet::new();
    for n in nodes.iter() {
        let NodeData::Spec(s) = &n.data else {
            continue;
        };
        with_specs.insert(s.feature.clone());
        if s.retired || &*s.status == "retired" {
            continue;
        }
        let at = index(&s.status).unwrap_or(0);
        specs.entry(n.id.clone()).or_insert(Spec {
            feature: s.feature.clone(),
            agreed: at >= agreed,
            built: at >= built,
        });
    }
    // Done, Discussion and Idea come from a feature's own specs; only the rest look at others.
    let mut unfinished: BTreeSet<Id> = BTreeSet::new();
    let mut not_agreed: BTreeMap<Id, Vec<Wait>> = BTreeMap::new();
    for (id, s) in &specs {
        if !s.built {
            unfinished.insert(s.feature.clone());
        }
        if !s.agreed {
            not_agreed.entry(s.feature.clone()).or_default().push(Wait {
                id: id.clone(),
                why: "not agreed".to_owned(),
            });
        }
    }
    let own = |id: &Id| -> Stage {
        if !with_specs.contains(id) {
            Stage::Idea
        } else if !unfinished.contains(id) {
            Stage::Done
        } else if not_agreed.contains_key(id) {
            Stage::Discussion
        } else {
            Stage::Ready
        }
    };
    let features: BTreeMap<Id, Stage> = nodes
        .iter()
        .filter(|n| matches!(n.data, NodeData::Feature(_)))
        .map(|n| (n.id.clone(), own(&n.id)))
        .collect();

    let mut waits: BTreeMap<Id, Vec<Wait>> = BTreeMap::new();
    for e in edges.iter().filter(|e| e.kind == EdgeKind::Needs) {
        if let Some(stage) = features.get(&e.to) {
            if *stage != Stage::Done {
                waits.entry(e.from.clone()).or_default().push(Wait {
                    id: e.to.clone(),
                    why: "not done".to_owned(),
                });
            }
        } else if let (Some(from), Some(to)) = (specs.get(&e.from), specs.get(&e.to))
            && from.feature != to.feature
            && !from.built
            && !to.built
        {
            waits.entry(from.feature.clone()).or_default().push(Wait {
                id: e.to.clone(),
                why: format!("not built, needed by {}", e.from),
            });
        }
    }
    for i in issues
        .iter()
        .filter(|i| !i.ignored && i.severity == Severity::Error)
    {
        for id in &i.ids {
            if let Some(s) = specs.get(id).filter(|s| !s.built) {
                waits.entry(s.feature.clone()).or_default().push(Wait {
                    id: id.clone(),
                    why: i.code.as_str().to_owned(),
                });
            }
        }
    }

    for n in nodes.iter_mut() {
        let NodeData::Feature(f) = &mut n.data else {
            continue;
        };
        f.stage = features.get(&n.id).copied().unwrap_or_default();
        if f.stage == Stage::Discussion {
            f.waits_for = not_agreed.remove(&n.id).unwrap_or_default();
        }
        if f.stage == Stage::Ready
            && let Some(mut w) = waits.remove(&n.id)
        {
            w.sort_by(|a, b| (&a.id, &a.why).cmp(&(&b.id, &b.why)));
            w.dedup();
            f.stage = Stage::Decided;
            f.waits_for = w;
        }
    }
}

/// Who a held feature waits for. Not written like an ID, so no feature can have this name.
pub const MASTER: &str = "the Master";

/// Puts the Master's holds, each with its reason, over what the files say (MASTER-1). A hold
/// only ever takes Ready away: no other stage changes, so nothing here can start a feature.
pub fn with_holds(g: &mut Graph, holds: &BTreeMap<String, String>) {
    for n in &mut g.nodes {
        if let (NodeData::Feature(f), Some(why)) = (&mut n.data, holds.get(&*n.id))
            && f.stage == Stage::Ready
        {
            f.stage = Stage::Decided;
            f.waits_for = vec![Wait {
                id: MASTER.into(),
                why: why.clone(),
            }];
        }
    }
}

/// Puts the stage of each open run over what the files say (VERIFY-4). A feature that has gone
/// back to discussion, or is done, stays what it is.
pub fn with_runs(g: &mut Graph, runs: &BTreeMap<String, Stage>) {
    for n in &mut g.nodes {
        if let (NodeData::Feature(f), Some(stage)) = (&mut n.data, runs.get(&*n.id))
            && matches!(f.stage, Stage::Ready | Stage::Decided)
        {
            f.stage = *stage;
            f.waits_for.clear();
        }
    }
}

/// Puts every feature that is being discussed back in Discussion, whatever its specs were
/// (SHAPE-5). What names one in its `needs:` and could start waits for it. Nothing here can start
/// a feature.
pub fn with_talks(g: &mut Graph, talks: &BTreeSet<String>) {
    let mut waits: BTreeMap<Id, Vec<Wait>> = BTreeMap::new();
    for e in g.edges.iter().filter(|e| e.kind == EdgeKind::Needs) {
        if talks.contains(&*e.to) {
            waits.entry(e.from.clone()).or_default().push(Wait {
                id: e.to.clone(),
                why: "not done".to_owned(),
            });
        }
    }
    for n in &mut g.nodes {
        let NodeData::Feature(f) = &mut n.data else {
            continue;
        };
        if talks.contains(&*n.id) {
            if f.stage != Stage::Discussion {
                f.stage = Stage::Discussion;
                f.waits_for = vec![Wait {
                    id: n.id.clone(),
                    why: "being discussed".to_owned(),
                }];
            }
        } else if f.stage == Stage::Ready
            && let Some(w) = waits.remove(&n.id)
        {
            f.stage = Stage::Decided;
            f.waits_for = w;
        }
    }
}

/// What depends on a feature (SHAPE-5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Depends {
    /// Every feature that needs it, or a spec of it.
    pub features: Vec<Id>,
    /// Every spec of another feature that is linked to it or to a spec of it.
    pub specs: Vec<Id>,
}

pub fn depends(g: &Graph, feature: &str) -> Depends {
    let mut of: BTreeMap<&str, &str> = BTreeMap::new();
    for n in &g.nodes {
        if let NodeData::Spec(s) = &n.data
            && !s.retired
            && &*s.status != "retired"
        {
            of.entry(&n.id).or_insert(&s.feature);
        }
    }
    let ours = |id: &str| id == feature || of.get(id) == Some(&feature);
    let other = |id: &str| of.get(id).is_some_and(|f| *f != feature);
    let mut specs: BTreeSet<Id> = BTreeSet::new();
    for e in g.edges.iter().filter(|e| e.kind != EdgeKind::Contains) {
        if ours(&e.to) && other(&e.from) {
            specs.insert(e.from.clone());
        }
        // Two specs that clash do so both ways, whichever says it.
        if e.kind == EdgeKind::Clashes && ours(&e.from) && other(&e.to) {
            specs.insert(e.to.clone());
        }
    }
    let needs = feature_needs(g).into_iter();
    let needs = needs.filter(|(_, to)| to.iter().any(|t| **t == *feature));
    Depends {
        features: needs.map(|(from, _)| from).collect(),
        specs: specs.into_iter().collect(),
    }
}

/// A feature that can be built now, with the reason for its place in the order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ready {
    pub id: Id,
    pub title: String,
    /// The most important mission it serves, and that mission's place.
    pub mission: Option<(u32, Id)>,
    /// How many unfinished features wait for it.
    pub unblocks: usize,
    /// The day its last spec was agreed.
    pub agreed: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    pub id: Id,
    pub title: String,
    pub stage: Stage,
    pub waits_for: Vec<Wait>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Next {
    pub ready: Vec<Ready>,
    pub waiting: Vec<Waiting>,
}

/// The features each feature needs: the ones it names itself, and the ones its specs need a spec
/// of. Whether they are done doesn't matter.
pub fn feature_needs(g: &Graph) -> BTreeMap<Id, BTreeSet<Id>> {
    let mut feature_of: BTreeMap<&str, &Id> = BTreeMap::new();
    for n in &g.nodes {
        match &n.data {
            NodeData::Feature(_) => feature_of.insert(&n.id, &n.id),
            NodeData::Spec(s) => feature_of.insert(&n.id, &s.feature),
            _ => None,
        };
    }
    let mut out: BTreeMap<Id, BTreeSet<Id>> = BTreeMap::new();
    for e in g.edges.iter().filter(|e| e.kind == EdgeKind::Needs) {
        if let (Some(from), Some(to)) = (feature_of.get(&*e.from), feature_of.get(&*e.to))
            && from != to
        {
            out.entry((*from).clone())
                .or_default()
                .insert((*to).clone());
        }
    }
    out
}

/// The order to build in: the missions' order, then what unblocks the most, then the oldest
/// agreement, then the ID.
pub fn next(g: &Graph) -> Next {
    let missions: BTreeMap<&str, u32> = g
        .nodes
        .iter()
        .filter_map(|n| match &n.data {
            NodeData::Mission(m) => Some((&*n.id, m.order)),
            _ => None,
        })
        .collect();
    let goals: BTreeMap<&str, (u32, Id)> = g
        .nodes
        .iter()
        .filter_map(|n| match &n.data {
            NodeData::Goal(d) => {
                let m = d.mission.as_ref()?;
                Some((&*n.id, (*missions.get(&**m)?, m.clone())))
            }
            _ => None,
        })
        .collect();
    let mut agreed_on: BTreeMap<&str, &str> = BTreeMap::new();
    for n in &g.nodes {
        if let NodeData::Spec(s) = &n.data
            && !s.retired
            && &*s.status == "agreed"
            && let Some(since) = s.status_since.as_deref()
        {
            let d = agreed_on.entry(&s.feature).or_insert(since);
            *d = (*d).max(since);
        }
    }
    // How many unfinished features wait for each.
    let mut waiters: BTreeMap<Id, usize> = BTreeMap::new();
    let needs = feature_needs(g);
    for n in &g.nodes {
        if let NodeData::Feature(f) = &n.data
            && f.stage != Stage::Done
        {
            for to in needs.get(&n.id).into_iter().flatten() {
                *waiters.entry(to.clone()).or_default() += 1;
            }
        }
    }

    let mut out = Next::default();
    for n in &g.nodes {
        let NodeData::Feature(f) = &n.data else {
            continue;
        };
        let title = n.title.clone().unwrap_or_default();
        match f.stage {
            // Nobody waits to start these.
            Stage::Done | Stage::Executing | Stage::Checking | Stage::Accept => {}
            Stage::Ready => out.ready.push(Ready {
                id: n.id.clone(),
                title,
                mission: f
                    .goals
                    .iter()
                    .filter_map(|x| goals.get(&**x))
                    .min()
                    .cloned(),
                unblocks: waiters.get(&n.id).copied().unwrap_or(0),
                agreed: agreed_on.get(&*n.id).copied().unwrap_or("").to_owned(),
            }),
            stage => {
                out.waiting.push(Waiting {
                    id: n.id.clone(),
                    title,
                    stage,
                    waits_for: f.waits_for.clone(),
                });
            }
        }
    }
    out.ready.sort_by(|a, b| {
        let key = |r: &Ready| {
            (
                r.mission.as_ref().map_or(u32::MAX, |m| m.0),
                std::cmp::Reverse(r.unblocks),
                r.agreed.clone(),
                r.id.clone(),
            )
        };
        key(a).cmp(&key(b))
    });
    // The closest to being ready first.
    out.waiting
        .sort_by(|a, b| b.stage.cmp(&a.stage).then_with(|| a.id.cmp(&b.id)));
    out
}

/// What `plumb next` prints.
pub fn to_text(n: &Next) -> String {
    let mut out = String::new();
    if n.ready.is_empty() {
        let _ = writeln!(out, "Nothing is ready to build.");
    } else {
        let _ = writeln!(out, "Ready to build, in order");
    }
    for (i, r) in n.ready.iter().enumerate() {
        let _ = writeln!(out, "  {}. {}  {}", i + 1, r.id, r.title);
        let mission = match &r.mission {
            Some((k, m)) => format!("mission {k}, {m}"),
            None => "serves no mission".to_owned(),
        };
        let unblocks = match r.unblocks {
            0 => "unblocks nothing".to_owned(),
            1 => "unblocks 1 feature".to_owned(),
            k => format!("unblocks {k} features"),
        };
        let _ = writeln!(out, "     {mission} · {unblocks} · agreed {}", r.agreed);
    }
    if !n.waiting.is_empty() {
        let _ = writeln!(out, "\nWaiting");
    }
    for w in &n.waiting {
        let _ = writeln!(out, "  {}  {}  {}", w.id, w.stage.as_str(), w.title);
        if w.waits_for.is_empty() {
            let _ = writeln!(out, "     has no specs yet");
        }
        for x in &w.waits_for {
            let _ = writeln!(out, "     {}: {}", x.id, x.why);
            if &*x.id == MASTER {
                let _ = writeln!(out, "     `plumb lift {}` lifts the hold", w.id);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
