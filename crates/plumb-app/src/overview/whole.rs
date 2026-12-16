//! What the Project view shows, as plain data: everything from the vision down as a tree, and where
//! each box and line goes at zoom 1. Nothing here needs a window.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use gpui_kit::SharedString;
use plumb_core::Graph;
use plumb_core::model::{Id, NodeData, Stage};
use plumb_run::board::Column;
use plumb_ui::graph::{Line, card_height};

use crate::present::{Turn, turn};

/// A goal shows this many features; the rest are behind "… more" (PROJECT-4).
pub const SHOWN: usize = 6;

/// Where each column starts, and how wide it is. The lines between features go around them, so
/// there is room on both sides of the last one.
const COLUMNS: [(f32, f32); 4] = [(16., 160.), (212., 200.), (448., 200.), (696., 420.)];
pub const WIDTH: f32 = 1192.;
pub const PAD: f32 = 16.;
const ROW_H: f32 = 30.;
const ROW_GAP: f32 = 6.;
const GOAL_GAP: f32 = 16.;
const MISSION_GAP: f32 = 28.;
/// How far the lines between features go out, at most, on the left and on the right.
const OUT: (f32, f32) = (40., 64.);

#[derive(Debug, Clone)]
pub struct Feature {
    pub id: Id,
    pub title: SharedString,
    pub stage: Stage,
    /// An agent has stopped until the owner says something.
    pub asks: bool,
    /// What happens now, or what it waits for: the words of its card on the board.
    pub says: SharedString,
}

impl Feature {
    pub fn turn(&self) -> Turn {
        turn(self.stage, self.asks)
    }

    /// The stage in words, which the colour is never without.
    pub fn label(&self) -> String {
        let stage = self.stage.as_str();
        if self.asks {
            format!("{stage} · asks you")
        } else {
            stage.to_owned()
        }
    }
}

/// A goal, or with no ID the features that serve none.
#[derive(Debug, Clone)]
pub struct Goal {
    pub id: Option<Id>,
    pub title: SharedString,
    /// Indexes into [`Whole::features`]: yours first, done last.
    pub features: Vec<usize>,
}

/// A mission, or with no ID the goals that serve none.
#[derive(Debug, Clone)]
pub struct Mission {
    pub id: Option<Id>,
    pub text: SharedString,
    pub goals: Vec<Goal>,
}

#[derive(Debug, Clone)]
pub struct Vision {
    pub id: Id,
    pub title: SharedString,
    pub says: SharedString,
}

/// Everything from the vision down, each thing once.
#[derive(Debug, Clone, Default)]
pub struct Whole {
    pub vision: Option<Vision>,
    pub missions: Vec<Mission>,
    pub features: Vec<Feature>,
    /// What each feature needs, and what needs it.
    needs: BTreeMap<Id, BTreeSet<Id>>,
    needed_by: BTreeMap<Id, BTreeSet<Id>>,
    /// Each feature's index, and the mission and goal it's under.
    pub home: HashMap<Id, (usize, usize, usize)>,
}

impl Whole {
    /// `columns` is the board, which has the stage that `plumb show` gives.
    pub fn new(g: &Graph, columns: &[Column]) -> Whole {
        let text = |s: &Option<String>| SharedString::from(s.clone().unwrap_or_default());
        let mut out = Whole::default();
        // An ID that two files use is an error in lint. Here, as on the board, the first counts.
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut missions: Vec<(u32, Mission)> = Vec::new();
        let mut goals: Vec<(Option<Id>, Goal)> = Vec::new();
        for n in g.nodes.iter().filter(|n| {
            let shown = matches!(
                n.data,
                NodeData::Vision(_) | NodeData::Mission(_) | NodeData::Goal(_)
            );
            shown && seen.insert(&n.id)
        }) {
            match &n.data {
                NodeData::Vision(_) => {
                    out.vision = Some(Vision {
                        id: n.id.clone(),
                        title: text(&n.title),
                        says: text(&n.summary),
                    });
                }
                NodeData::Mission(m) => missions.push((
                    m.order,
                    Mission {
                        id: Some(n.id.clone()),
                        text: m.text.clone().into(),
                        goals: vec![],
                    },
                )),
                NodeData::Goal(d) => goals.push((
                    d.mission.clone(),
                    Goal {
                        id: Some(n.id.clone()),
                        title: text(&n.title),
                        features: vec![],
                    },
                )),
                _ => {}
            }
        }
        missions.sort_by_key(|(order, _)| *order);

        // The board's columns have their own order, such as the one of `plumb next` in Ready.
        let mut cards = HashMap::new();
        for c in columns {
            for (i, card) in c.cards.iter().enumerate() {
                cards.insert(&*card.id, (i, c.stage, card));
            }
        }
        let goal_at: HashMap<Id, usize> = goals
            .iter()
            .enumerate()
            .filter_map(|(i, (_, g))| Some((g.id.clone()?, i)))
            .collect();
        let mut none = Goal {
            id: None,
            title: "Serves no goal".into(),
            features: vec![],
        };
        let mut place: Vec<usize> = Vec::new();
        for n in &g.nodes {
            let NodeData::Feature(f) = &n.data else {
                continue;
            };
            if !seen.insert(&n.id) {
                continue;
            }
            let ix = out.features.len();
            let card = cards.get(&*n.id);
            place.push(card.map_or(usize::MAX, |(i, ..)| *i));
            out.features.push(Feature {
                id: n.id.clone(),
                title: text(&n.title),
                // A feature that was just added isn't on the board for a moment.
                stage: card.map_or(f.stage, |(_, stage, _)| *stage),
                asks: card.is_some_and(|(_, _, c)| c.asks),
                says: card.map_or_else(Default::default, |(_, _, c)| c.says.clone().into()),
            });
            let first = f.goals.iter().find_map(|x| goal_at.get(x));
            match first.and_then(|i| goals.get_mut(*i)) {
                Some((_, goal)) => goal.features.push(ix),
                None => none.features.push(ix),
            }
        }

        let mut no_mission = Mission {
            id: None,
            text: "Serves no mission".into(),
            goals: vec![],
        };
        if !none.features.is_empty() {
            goals.push((None, none));
        }
        for (mission, mut goal) in goals {
            goal.features.sort_by_key(|i| {
                let f = &out.features[*i];
                let turn = f.turn();
                // A question before a result, a result before a discussion, and what is closest
                // to the end before the rest.
                (turn, !f.asks, std::cmp::Reverse(f.stage), place[*i])
            });
            let home = missions
                .iter_mut()
                .find(|(_, m)| mission.is_some() && m.id == mission);
            match home {
                Some((_, m)) => m.goals.push(goal),
                None => no_mission.goals.push(goal),
            }
        }
        out.missions = missions.into_iter().map(|(_, m)| m).collect();
        if !no_mission.goals.is_empty() {
            out.missions.push(no_mission);
        }
        for (m, mission) in out.missions.iter().enumerate() {
            for (k, goal) in mission.goals.iter().enumerate() {
                for f in &goal.features {
                    out.home.insert(out.features[*f].id.clone(), (*f, m, k));
                }
            }
        }
        out.needs = plumb_core::stage::feature_needs(g);
        for (from, to) in &out.needs {
            for to in to {
                let by = out.needed_by.entry(to.clone()).or_default();
                by.insert(from.clone());
            }
        }
        out
    }

    pub fn needs(&self, id: &str) -> impl Iterator<Item = &Id> {
        self.needs.get(id).into_iter().flatten()
    }

    pub fn unlocks(&self, id: &str) -> impl Iterator<Item = &Id> {
        self.needed_by.get(id).into_iter().flatten()
    }

    pub fn goal(&self, id: &Option<Id>) -> Option<&Goal> {
        let mut goals = self.missions.iter().flat_map(|m| &m.goals);
        goals.find(|g| g.id == *id)
    }

    /// The chosen feature and all that a line joins it to, the chosen one first. Empty when
    /// something else is chosen.
    pub fn joined(&self, chosen: Option<&Key>) -> Vec<Id> {
        let Some(Key::Node(id)) = chosen else {
            return vec![];
        };
        if !self.home.contains_key(id) {
            return vec![];
        }
        let mut out = vec![id.clone()];
        for other in self.needs(id).chain(self.unlocks(id)) {
            if !out.contains(other) {
                out.push(other.clone());
            }
        }
        out
    }

    /// The features a goal shows: the ones that matter now. One that the chosen feature is
    /// joined to takes the place of the last that isn't, so nothing else moves.
    fn shown(&self, goal: &Goal, joined: &[Id]) -> Vec<usize> {
        let all = &goal.features;
        let mut out: Vec<usize> = all.iter().copied().take(SHOWN).collect();
        for id in joined {
            let Some((ix, ..)) = self.home.get(id) else {
                continue;
            };
            if !all.contains(ix) || out.contains(ix) {
                continue;
            }
            let free = out
                .iter()
                .rposition(|f| !joined.contains(&self.features[*f].id));
            if let Some(free) = free {
                out[free] = *ix;
            }
        }
        out
    }

    /// "2 of 5 done".
    pub fn done<'a>(&self, goals: impl Iterator<Item = &'a Goal>) -> String {
        let all: Vec<usize> = goals.flat_map(|g| g.features.iter().copied()).collect();
        let done = all
            .iter()
            .filter(|f| self.features[**f].stage == Stage::Done)
            .count();
        match all.len() {
            0 => "No features yet".into(),
            n => format!("{done} of {n} done"),
        }
    }

    /// The features of a goal that its list shows: the words are in the ID, the title or the
    /// stage.
    pub fn listed(&self, goal: &Goal, words: &str, stage: Option<Stage>) -> Vec<usize> {
        let words = words.trim().to_lowercase();
        let has = |s: &str| s.to_lowercase().contains(&words);
        goal.features
            .iter()
            .copied()
            .filter(|f| {
                let f = &self.features[*f];
                stage.is_none_or(|s| s == f.stage)
                    && (has(&f.id) || has(&f.title) || has(f.stage.as_str()))
            })
            .collect()
    }
}

/// What can be chosen: a node, or a goal's "… more".
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    Node(Id),
    More(Option<Id>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Vision,
    Mission(usize),
    Goal(usize, usize),
    Feature(usize),
    More(usize, usize),
}

#[derive(Debug, Clone)]
pub struct Spot {
    /// None for the box of what serves nothing: there is no file to open.
    pub key: Option<Key>,
    pub what: What,
    pub column: usize,
    pub rect: Rect,
    pub parent: Option<usize>,
}

/// Every box at zoom 1, in reading order.
#[derive(Debug, Default)]
pub struct Layout {
    pub spots: Vec<Spot>,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Up,
    Down,
    Left,
    Right,
}

impl Layout {
    pub fn new(w: &Whole, chosen: Option<&Key>) -> Layout {
        let joined = w.joined(chosen);
        let mut out = Layout::default();
        let mut put = |key, what, column: usize, y, h, parent| {
            let (x, w) = COLUMNS[column];
            out.spots.push(Spot {
                key,
                what,
                column,
                rect: Rect { x, y, w, h },
                parent,
            });
            out.spots.len() - 1
        };
        let mut y = PAD;
        let node = |id: &Option<Id>| id.clone().map(Key::Node);
        // A card is as tall as its name needs.
        let tall = |column: usize, name: &str| card_height(COLUMNS[column].1, name, None, true);
        let mut vision_h = 0.;
        let vision = w.vision.as_ref().map(|v| {
            let key = Some(Key::Node(v.id.clone()));
            vision_h = card_height(COLUMNS[0].1, &v.title, Some(&v.says), false);
            put(key, What::Vision, 0, y, vision_h, None)
        });
        for (m, mission) in w.missions.iter().enumerate() {
            let top = y;
            // What serves nothing hangs under nothing.
            let under = vision.filter(|_| mission.id.is_some());
            let mission_h = tall(1, &mission.text);
            let parent = put(node(&mission.id), What::Mission(m), 1, y, mission_h, under);
            for (k, goal) in mission.goals.iter().enumerate() {
                let top = y;
                let under = mission.id.is_some().then_some(parent);
                let goal_h = tall(2, &goal.title);
                let parent = put(node(&goal.id), What::Goal(m, k), 2, y, goal_h, under);
                let under = goal.id.is_some().then_some(parent);
                for f in w.shown(goal, &joined) {
                    let key = Some(Key::Node(w.features[f].id.clone()));
                    put(key, What::Feature(f), 3, y, ROW_H, under);
                    y += ROW_H + ROW_GAP;
                }
                if goal.features.len() > SHOWN {
                    let key = Some(Key::More(goal.id.clone()));
                    put(key, What::More(m, k), 3, y, ROW_H, under);
                    y += ROW_H + ROW_GAP;
                }
                y = (y - ROW_GAP).max(top + goal_h) + GOAL_GAP;
            }
            y = (y - GOAL_GAP).max(top + mission_h) + MISSION_GAP;
        }
        out.height = (y - MISSION_GAP).max(PAD + vision_h) + PAD;
        out
    }

    pub fn at(&self, key: &Key) -> Option<usize> {
        self.spots.iter().position(|s| s.key.as_ref() == Some(key))
    }

    /// Where an arrow key goes: along the column, to what it's under, or to the first thing
    /// under it. With nothing there, the nearest box of the next column that has any. Call it on
    /// the layout with nothing chosen: what is joined to the chosen one takes the place of others,
    /// and a walk through those could go round in a circle.
    pub fn step(&self, from: Option<usize>, way: Way) -> Option<&Key> {
        let Some((at, here)) = from.and_then(|at| Some((at, self.spots.get(at)?))) else {
            return self.spots.iter().find_map(|s| s.key.as_ref());
        };
        let real = |(_, s): &(usize, &Spot)| s.key.is_some();
        let all = || self.spots.iter().enumerate().filter(real);
        let near = |column: usize| {
            let gap = |s: &Spot| (s.rect.y - here.rect.y).abs();
            all()
                .filter(|(_, s)| s.column == column)
                .min_by(|(_, a), (_, b)| gap(a).total_cmp(&gap(b)))
        };
        let to = match way {
            Way::Down => all().find(|(i, s)| *i > at && s.column == here.column),
            Way::Up => all().rfind(|(i, s)| *i < at && s.column == here.column),
            Way::Left => all()
                .find(|(i, _)| here.parent == Some(*i))
                .or_else(|| (0..here.column).rev().find_map(near)),
            Way::Right => all()
                .find(|(_, s)| s.parent == Some(at))
                .or_else(|| (here.column + 1..COLUMNS.len()).find_map(near)),
        };
        to.and_then(|(_, s)| s.key.as_ref())
    }

    /// The lines at zoom 1. With a feature chosen, only the ones to what it needs, on the left,
    /// and from what needs it, on the right (PROJECT-3); else what holds what.
    pub fn lines(&self, w: &Whole, chosen: Option<&Key>) -> Vec<Line> {
        let feature = match chosen {
            Some(Key::Node(id)) if w.home.contains_key(id) => id,
            _ => {
                let held = self.spots.iter().filter_map(|s| {
                    let p = self.spots.get(s.parent?)?.rect;
                    Some(Line::Holds {
                        from: (p.x + p.w, p.y + ROW_H / 2.),
                        to: (s.rect.x, s.rect.y + ROW_H / 2.),
                    })
                });
                return held.collect();
            }
        };
        // One that its goal has no room for is behind that goal's "… more".
        let spot = |id: &Id| {
            let key = Key::Node(id.clone());
            let at = self.at(&key).or_else(|| {
                let (_, m, k) = w.home.get(id)?;
                self.at(&Key::More(w.missions.get(*m)?.goals.get(*k)?.id.clone()))
            });
            at.map(|i| self.spots[i].rect)
        };
        let Some(here) = spot(feature) else {
            return vec![];
        };
        let mid = |r: &Rect| r.y + r.h / 2.;
        let out = |to: &Rect, most: f32| (14. + (mid(to) - mid(&here)).abs() * 0.1).min(most);
        let needs = w.needs(feature).filter_map(spot).map(|to| Line::Arrow {
            from: (here.x, mid(&here)),
            to: (to.x, mid(&to)),
            out: -out(&to, OUT.0),
        });
        let unlocks = w.unlocks(feature).filter_map(spot).map(|by| Line::Arrow {
            from: (by.x + by.w, mid(&by)),
            to: (here.x + here.w, mid(&here)),
            out: out(&by, OUT.1),
        });
        let mut all: Vec<Line> = Vec::new();
        for l in needs.chain(unlocks) {
            if !all.contains(&l) {
                all.push(l);
            }
        }
        all
    }
}
