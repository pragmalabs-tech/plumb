//! What changed while the owner was away (DESK-5): the board as they last saw it, kept beside the
//! runs, next to the board as it is now.

use std::collections::BTreeMap;

use plumb_core::model::Stage;
use serde::{Deserialize, Serialize};

use crate::board::{Card, Column};
use crate::store::{Store, now, write};

const FILE: &str = "left.json";

/// What each feature said when Plumb was last in front.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Left {
    pub at: u64,
    cards: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Finished,
    Moving,
    Waits,
    Held,
}

/// One thing that changed: the feature, and what it's at now as the rest of a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct News {
    pub part: Part,
    pub id: String,
    pub says: String,
}

impl Left {
    pub fn new(columns: &[Column]) -> Left {
        let all = all(columns);
        Left {
            at: now(),
            cards: all.map(|n| (n.id, n.says)).collect(),
        }
    }

    /// What isn't as it was, in the order it's shown.
    pub fn since(&self, columns: &[Column]) -> Vec<News> {
        let mut out: Vec<News> = all(columns)
            .filter(|n| self.cards.get(&n.id) != Some(&n.says))
            .collect();
        out.sort_by_key(|n| n.part);
        out
    }

    /// Whether the two say the same, whenever that was.
    pub fn is_same(&self, other: &Left) -> bool {
        self.cards == other.cards
    }
}

fn all(columns: &[Column]) -> impl Iterator<Item = News> {
    let cards = columns
        .iter()
        .flat_map(|c| c.cards.iter().map(|card| (c.stage, card)));
    cards.filter_map(|(stage, c)| {
        let (part, says) = news(stage, c)?;
        let id = c.id.to_string();
        Some(News { part, id, says })
    })
}

/// No times and no steps: those go on all the time, and aren't news. None for an idea that only
/// waits, because nobody has done anything about it.
fn news(stage: Stage, c: &Card) -> Option<(Part, String)> {
    let says = c.says.trim().trim_end_matches('.');
    if c.asks {
        let question = says.strip_prefix("Asks you: ").filter(|_| !c.failed);
        let says = match question {
            _ if c.failed => "failed its checks twice.".into(),
            Some(q) => format!("has a question: {q}"),
            None => "has a question.".to_owned(),
        };
        return Some((Part::Waits, says));
    }
    if c.works {
        let says = match stage {
            Stage::Executing => "is being built.",
            Stage::Checking => "is being checked.",
            Stage::Idea | Stage::Discussion => "is being written by the Shaper.",
            _ => "is being looked at by the Master.",
        };
        return Some((Part::Moving, says.into()));
    }
    Some(match stage {
        Stage::Done => (Part::Finished, "is done.".into()),
        Stage::Accept if c.waits => (
            Part::Finished,
            "passed every check and waits for you to accept it.".into(),
        ),
        Stage::Discussion => (Part::Waits, "waits for you to agree it.".into()),
        Stage::Ready => (Part::Moving, "is ready to build.".into()),
        Stage::Decided => {
            let says = match says.strip_prefix("Held by the Master: ") {
                Some(why) => format!("is held by the Master: {why}."),
                None => format!("{}.", says.replacen("Waits", "waits", 1)),
            };
            (Part::Held, says)
        }
        // A run that has no worker and asks nothing: it broke off, or was stopped.
        Stage::Executing | Stage::Checking | Stage::Accept => {
            (Part::Waits, format!("doesn't go on: {says}."))
        }
        Stage::Idea => return None,
    })
}

impl Store {
    /// None before Plumb was ever in front on this repo. One that can't be read counts as none:
    /// it's only a reminder.
    pub fn left(&self) -> Option<Left> {
        let text = std::fs::read_to_string(self.folder().join(FILE)).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn save_left(&self, left: &Left) -> Result<(), String> {
        write(self.folder(), FILE, left)
    }
}
