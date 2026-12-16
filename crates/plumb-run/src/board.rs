//! Where every feature is, for the board (BOARD-1, BOARD-2): the stages as columns, and what
//! each card says. Worked out from the same files as `plumb show`, so both always agree.

use std::collections::{BTreeMap, BTreeSet};

use plumb_core::Graph;
use plumb_core::model::{Id, NodeData, Stage, Wait};
use plumb_core::stage::{self, MASTER};

use crate::crew::Doing;
use crate::shape;
use crate::store::{Phase, Run, State, Store};

/// Every stage in order, one column each.
pub const STAGES: [Stage; 8] = [
    Stage::Idea,
    Stage::Discussion,
    Stage::Decided,
    Stage::Ready,
    Stage::Executing,
    Stage::Checking,
    Stage::Accept,
    Stage::Done,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    pub stage: Stage,
    pub cards: Vec<Card>,
}

/// A feature or a waiting idea.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub id: Id,
    pub title: String,
    /// What happens now, or what it waits for.
    pub says: String,
    /// An agent has stopped until the owner says something.
    pub asks: bool,
}

/// The board as the files and the runs are now. Without a store, as in a folder that isn't a git
/// repo, it's what the files say. `live` tells whether a run's worker is there.
pub fn board(
    mut g: Graph,
    store: Option<&Store>,
    live: impl Fn(&Run) -> bool,
) -> Result<Vec<Column>, String> {
    // Read once: a run that moves on in between can't have the column of one step and the words
    // of another.
    let runs = store.map(Store::all).unwrap_or_default();
    if let Some(s) = store {
        s.overlay_with(&mut g, &runs)?;
    }
    // The newest run of each feature. `all` gives the oldest first.
    let mut runs: BTreeMap<&str, &Run> = runs.iter().map(|r| (r.feature.as_str(), r)).collect();
    // What is being discussed isn't being built, so the talk is what happens now.
    let talks = store.map(shape::open).unwrap_or_default();
    runs.extend(talks.iter().map(|(r, t)| (t.about(r), r)));
    let ready: Vec<Id> = stage::next(&g).ready.into_iter().map(|r| r.id).collect();
    let mut done_on: BTreeMap<&str, &str> = BTreeMap::new();
    for n in &g.nodes {
        if let NodeData::Spec(s) = &n.data
            && let Some(since) = s.status_since.as_deref().filter(|_| !s.retired)
        {
            let d = done_on.entry(&s.feature).or_insert(since);
            *d = (*d).max(since);
        }
    }

    let mut columns = STAGES.map(|stage| Column {
        stage,
        cards: Vec::new(),
    });
    // An ID that two files use is an error in lint. Here, as in `plumb show`, the first counts.
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for n in &g.nodes {
        let mut title = n.title.clone().unwrap_or_default();
        let (stage, (says, asks)) = match &n.data {
            NodeData::Idea(i) => {
                let Some(stage) = i.stage else {
                    continue;
                };
                let first = i.said.lines().find(|l| !l.trim().is_empty());
                title = first.unwrap_or("").trim_start_matches('#').trim().into();
                let says = runs.get(&*n.id).and_then(|r| now(r, live(r)));
                let waits = || ("Waits for a feature".into(), false);
                (stage, says.unwrap_or_else(waits))
            }
            NodeData::Feature(f) => {
                let run = runs.get(&*n.id).filter(|_| f.stage != Stage::Done);
                let says = run.and_then(|r| now(r, live(r)));
                let waits = || {
                    let on = done_on.get(&*n.id).copied();
                    (waits(&n.id, f.stage, &f.waits_for, &ready, on), false)
                };
                (f.stage, says.unwrap_or_else(waits))
            }
            _ => continue,
        };
        if !seen.insert(&n.id) {
            continue;
        }
        if let Some(c) = columns.iter_mut().find(|c| c.stage == stage) {
            c.cards.push(Card {
                id: n.id.clone(),
                title,
                says,
                asks,
            });
        }
    }
    for c in &mut columns {
        match c.stage {
            // As `plumb next` has them.
            Stage::Ready => c
                .cards
                .sort_by_key(|c| ready.iter().position(|r| *r == c.id)),
            // What was done last is what the owner looks for.
            Stage::Done => c
                .cards
                .sort_by_key(|c| std::cmp::Reverse(done_on.get(&*c.id).copied())),
            _ => {}
        }
    }
    Ok(columns.into())
}

/// What a run says about its feature, and whether it asks the owner. None when it says nothing
/// about now: it's merged, or it ended before anything was begun.
fn now(r: &Run, live: bool) -> Option<(String, bool)> {
    if !r.is_open() && !(live && r.is_going()) {
        return None;
    }
    // Then it's the specs that wait, as in a feature nobody has talked about.
    if r.phase == Phase::Shape && r.state == State::Waiting {
        return None;
    }
    Some(match &r.state {
        State::Asks(q) => {
            let q = q.question.split_whitespace().collect::<Vec<_>>().join(" ");
            let sep = if q.is_empty() { "" } else { ": " };
            (format!("Asks you{sep}{q}"), true)
        }
        State::Failed => ("Asks you: it failed its checks twice".into(), true),
        State::Working if live => {
            let Doing { is, seconds, .. } = Doing::new(r, live);
            (format!("{is} · {}", minutes(seconds)), false)
        }
        _ => (Doing::new(r, live).is, false),
    })
}

/// Whole minutes: a board that counts seconds would never be still.
pub fn minutes(seconds: u64) -> String {
    match seconds {
        0..60 => "under 1 min".into(),
        s => crate::crew::time(s),
    }
}

/// What a feature without a run waits for.
fn waits(id: &str, stage: Stage, on: &[Wait], ready: &[Id], done: Option<&str>) -> String {
    match stage {
        Stage::Idea => "Waits for its first spec".into(),
        Stage::Discussion => match on {
            // Opened again: what it was doesn't count until the owner says so.
            [one] if *one.id == *id => "Waits for you to agree it again".into(),
            [one] => format!("Waits for you to agree {}", one.id),
            all => format!("Waits for you to agree {} specs", all.len()),
        },
        Stage::Decided => {
            if let Some(w) = on.iter().find(|w| &*w.id == MASTER) {
                return format!("Held by the Master: {}", w.why);
            }
            // An error is on one of its own specs, and its code is one word; the rest is work
            // that has to be done first.
            let is_error = |w: &&Wait| plumb_core::Code::parse(&w.why).is_some();
            let mut needs: Vec<&str> = on.iter().filter(|w| !is_error(w)).map(|w| &*w.id).collect();
            needs.dedup();
            let errors: Vec<&Wait> = on.iter().filter(is_error).collect();
            let mut says = Vec::new();
            if !needs.is_empty() {
                says.push(needs.join(", "));
            }
            match errors[..] {
                [] => {}
                [w] => says.push(format!("a fix of {} in {}", w.why, w.id)),
                _ => says.push(format!("fixes of {} errors in its specs", errors.len())),
            }
            format!("Waits for {}", says.join(", and "))
        }
        Stage::Ready => match ready.iter().position(|r| **r == *id) {
            Some(i) if i > 0 => match ready.get(i - 1) {
                Some(before) => format!("Comes after {before}"),
                None => String::new(),
            },
            _ => "Next to build".into(),
        },
        Stage::Done => done.map_or_else(|| "Done".into(), |d| format!("Done {d}")),
        // Only a run puts it here, and then the run says it.
        Stage::Executing | Stage::Checking | Stage::Accept => String::new(),
    }
}
