//! What the Project view shows, as plain data: everything from the vision down as a tree, and where
//! each box and line goes at zoom 1. Nothing here needs a window.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use gpui_kit::SharedString;
use plumb_core::Graph;
use plumb_core::model::{Id, NodeData, Stage};
use plumb_run::board::Column;
use plumb_ui::graph::{Line, height_of, lines_in};

use crate::present::{Turn, turn};

/// A goal shows this many features; the rest are behind "… more" (PROJECT-4).
pub const SHOWN: usize = 6;

/// A feature's box has this many lines for its specs. One that has more says how many.
const SPECS: usize = 3;

// Where everything goes, from `design/factory/project.html`.
/// Where each column starts, and how wide it is.
pub const COLUMNS: [(f32, f32); 4] = [(24., 190.), (256., 220.), (518., 230.), (790., 390.)];
pub const WIDTH: f32 = 1274.;
/// Around the graph, and around what is brought into view.
pub const PAD: f32 = 24.;
/// Under the headings of the columns.
const TOP: f32 = 40.;
const BOTTOM: f32 = 32.;
const VISION_H: f32 = 136.;
const MISSION_H: f32 = 88.;
const GOAL_H: f32 = 66.;
const MORE_H: f32 = 48.;
const GAP: f32 = 12.;
const MISSION_GAP: f32 = 26.;
/// An arrow ends this far under the top of a box, and begins at its middle, so one that comes and
/// one that goes are apart.
const ARRIVES: f32 = 22.;
/// How far out the lines go: on the left, and on the right the first, the second and the last.
const LEFT: f32 = 21.;
const RIGHT: (f32, f32, f32) = (26., 48., 70.);

/// A spec as a line in its feature's box.
#[derive(Debug, Clone)]
pub struct Spec {
    pub id: Id,
    pub text: SharedString,
    /// It's built, or it was checked and waits for the owner to accept it.
    pub proven: bool,
}

#[derive(Debug, Clone)]
pub struct Feature {
    pub id: Id,
    pub title: SharedString,
    pub stage: Stage,
    /// An agent has stopped until the owner says something.
    pub asks: bool,
    /// What happens now, or what it waits for: the words of its card on the board.
    pub says: SharedString,
    /// Without the retired ones.
    pub specs: Vec<Spec>,
}

impl Feature {
    /// The specs that its box shows, and how many more there are.
    pub fn first_specs(&self) -> (&[Spec], usize) {
        let all = self.specs.len();
        let first = if all > SPECS { SPECS - 1 } else { all };
        (&self.specs[..first], all - first)
    }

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
    /// What its box shows: the ID, and its text on as many lines as that takes.
    pub lines: usize,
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
    /// `built` tells it of a spec's status, and `lines` how many lines a mission's box has for
    /// this text.
    pub fn new(
        g: &Graph,
        columns: &[Column],
        built: impl Fn(&str) -> bool,
        lines: impl Fn(&str) -> usize,
    ) -> Whole {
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
                        lines: lines(&m.text),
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
        let mut specs: HashMap<&str, Vec<Spec>> = HashMap::new();
        for n in &g.nodes {
            let NodeData::Spec(s) = &n.data else {
                continue;
            };
            if !s.retired && &*s.status != "retired" && seen.insert(&n.id) {
                specs.entry(&s.feature).or_default().push(Spec {
                    id: n.id.clone(),
                    text: s.text.replace(['`', '*'], "").into(),
                    proven: built(&s.status),
                });
            }
        }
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
            // A feature that was just added isn't on the board for a moment.
            let stage = card.map_or(f.stage, |(_, stage, _)| *stage);
            let mut specs = specs.remove(&*n.id).unwrap_or_default();
            if stage == Stage::Accept {
                // Only what was proven for every spec gets there.
                specs.iter_mut().for_each(|s| s.proven = true);
            }
            out.features.push(Feature {
                id: n.id.clone(),
                title: text(&n.title),
                stage,
                asks: card.is_some_and(|(_, _, c)| c.asks),
                says: card.map_or_else(Default::default, |(_, _, c)| c.says.clone().into()),
                specs,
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
            lines: 2,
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

    pub fn feature(&self, id: &str) -> Option<&Feature> {
        let (ix, ..) = self.home.get(id)?;
        self.features.get(*ix)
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
    pub fn shown(&self, goal: &Goal, joined: &[Id]) -> Vec<usize> {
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

    /// What a goal has no room for, in the order of its list: "3 ready, 4 idea, 11 done".
    pub fn hidden(&self, goal: &Goal, joined: &[Id]) -> String {
        let shown = self.shown(goal, joined);
        let mut of: Vec<(Stage, usize)> = Vec::new();
        for f in goal.features.iter().filter(|f| !shown.contains(f)) {
            let stage = self.features[*f].stage;
            match of.iter_mut().find(|(s, _)| *s == stage) {
                Some((_, n)) => *n += 1,
                None => of.push((stage, 1)),
            }
        }
        let say = |(s, n): &(Stage, usize)| format!("{n} {}", s.as_str().to_lowercase());
        of.iter().map(say).collect::<Vec<_>>().join(", ")
    }

    /// "2 of 5 done".
    pub fn done<'a>(&self, goals: impl Iterator<Item = &'a Goal>) -> String {
        let all: Vec<usize> = goals.flat_map(|g| g.features.iter().copied()).collect();
        let done = all
            .iter()
            .filter(|f| self.features[**f].stage == Stage::Done)
            .count();
        match all.len() {
            0 => "No features".into(),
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

impl Rect {
    fn mid(&self) -> f32 {
        self.y + self.h / 2.
    }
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

/// Puts a box beside the middle of what it holds. `all` starts with it, at index `at`, and has
/// everything under it, which moves down when the box is the taller one. Gives where it all ends.
fn beside(all: &mut [Spot], at: usize, holds: &[usize], top: f32) -> f32 {
    let Some((this, under)) = all.split_first_mut() else {
        return top;
    };
    let mid = |i: &usize| under.get(i - at - 1).map(|s| s.rect.mid());
    let ends = holds.first().and_then(mid).zip(holds.last().and_then(mid));
    let y = ends.map_or(top, |(a, b)| (a + b) / 2. - this.rect.h / 2.);
    let down = (top - y).max(0.);
    this.rect.y = y + down;
    let mut bottom = this.rect.y + this.rect.h;
    for s in under {
        s.rect.y += down;
        bottom = bottom.max(s.rect.y + s.rect.h);
    }
    bottom
}

impl Layout {
    pub fn new(w: &Whole, chosen: Option<&Key>) -> Layout {
        let joined = w.joined(chosen);
        let mut all: Vec<Spot> = Vec::new();
        let put = |all: &mut Vec<Spot>, key, what, column: usize, h, parent| {
            let (x, w) = COLUMNS[column];
            all.push(Spot {
                key,
                what,
                column,
                rect: Rect { x, y: 0., w, h },
                parent,
            });
            all.len() - 1
        };
        let node = |id: &Option<Id>| id.clone().map(Key::Node);
        // A box is as tall as its name needs.
        let tall = |column: usize, name: &str, serif: bool, text: Option<&str>| {
            height_of(lines_in(COLUMNS[column].1, name, serif, text))
        };
        let vision = w.vision.as_ref().map(|v| {
            let key = Some(Key::Node(v.id.clone()));
            let h = tall(0, &v.title, true, Some(&v.says)).max(VISION_H);
            put(&mut all, key, What::Vision, 0, h, None)
        });
        let mut y = TOP;
        let mut missions = Vec::new();
        for (m, mission) in w.missions.iter().enumerate() {
            // What serves nothing hangs under nothing.
            let under = vision.filter(|_| mission.id.is_some());
            let h = height_of(mission.lines).max(MISSION_H);
            let here = put(&mut all, node(&mission.id), What::Mission(m), 1, h, under);
            missions.push(here);
            let top = y;
            let mut goals = Vec::new();
            for (k, goal) in mission.goals.iter().enumerate() {
                let under = mission.id.is_some().then_some(here);
                let h = tall(2, &goal.title, false, None).max(GOAL_H);
                let here = put(&mut all, node(&goal.id), What::Goal(m, k), 2, h, under);
                goals.push(here);
                let under = goal.id.is_some().then_some(here);
                let top = y;
                let mut features = Vec::new();
                for f in w.shown(goal, &joined) {
                    let one = &w.features[f];
                    let (first, more) = one.first_specs();
                    let specs = first.len() + usize::from(more > 0);
                    let h = height_of(lines_in(COLUMNS[3].1, &one.title, false, None) + specs);
                    let key = Some(Key::Node(one.id.clone()));
                    features.push(put(&mut all, key, What::Feature(f), 3, h, under));
                }
                if goal.features.len() > SHOWN {
                    let key = Some(Key::More(goal.id.clone()));
                    features.push(put(&mut all, key, What::More(m, k), 3, MORE_H, under));
                }
                for f in &features {
                    all[*f].rect.y = y;
                    y += all[*f].rect.h + GAP;
                }
                y = beside(&mut all[here..], here, &features, top) + GAP;
            }
            y = beside(&mut all[here..], here, &goals, top) + MISSION_GAP;
        }
        let mut height = (y - MISSION_GAP).max(TOP);
        if let Some(v) = vision {
            height = height.max(beside(&mut all[v..], v, &missions, TOP));
        }
        Layout {
            spots: all,
            height: height + BOTTOM,
        }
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
            let gap = |s: &Spot| (s.rect.mid() - here.rect.mid()).abs();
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
    /// and from what needs it, on the right (PROJECT-3). Else what holds what, and on the right
    /// what is still waiting for what.
    pub fn lines(&self, w: &Whole, chosen: Option<&Key>) -> Vec<Line> {
        let keys = self.spots.iter().enumerate();
        let at: HashMap<&Key, usize> = keys
            .filter_map(|(i, s)| Some((s.key.as_ref()?, i)))
            .collect();
        // One that its goal has no room for is behind that goal's "… more".
        let spot = |id: &Id| {
            let shown = at.get(&Key::Node(id.clone()));
            let found = shown.or_else(|| {
                let (_, m, k) = w.home.get(id)?;
                at.get(&Key::More(w.missions.get(*m)?.goals.get(*k)?.id.clone()))
            });
            found.copied()
        };
        match chosen {
            Some(Key::Node(id)) if w.home.contains_key(id) => self.joins(w, id, spot),
            _ => {
                let mut all: Vec<Line> = self.spots.iter().filter_map(|s| self.held(s)).collect();
                all.extend(self.waits(w, spot));
                all
            }
        }
    }

    fn held(&self, s: &Spot) -> Option<Line> {
        let p = self.spots.get(s.parent?)?.rect;
        Some(Line::Holds {
            from: (p.x + p.w, p.mid()),
            to: (s.rect.x, s.rect.mid()),
        })
    }

    fn joins(&self, w: &Whole, id: &Id, spot: impl Fn(&Id) -> Option<usize>) -> Vec<Line> {
        let rect = |id: &Id| spot(id).map(|i| self.spots[i].rect);
        let Some(here) = rect(id) else {
            return vec![];
        };
        let needs = w.needs(id).filter_map(rect).map(|to| Line::Arrow {
            from: (here.x, here.mid()),
            to: (to.x, to.mid()),
            out: -LEFT,
        });
        let unlocks = w.unlocks(id).filter_map(rect).map(|by| Line::Arrow {
            from: (by.x + by.w, by.mid()),
            to: (here.x + here.w, here.mid()),
            out: RIGHT.0,
        });
        let mut all: Vec<Line> = Vec::new();
        for l in needs.chain(unlocks) {
            if !all.contains(&l) {
                all.push(l);
            }
        }
        all
    }

    /// From each feature that isn't done to the ones that wait for it.
    fn waits(&self, w: &Whole, spot: impl Fn(&Id) -> Option<usize>) -> Vec<Line> {
        let open = |id: &Id| {
            let f = w.home.get(id).map(|(f, ..)| &w.features[*f]);
            f.is_some_and(|f| f.stage != Stage::Done)
        };
        let mut from: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for (need, by) in w.needed_by.iter().filter(|(need, _)| open(need)) {
            let Some(a) = spot(need) else { continue };
            let by = by.iter().filter(|id| open(id)).filter_map(&spot);
            from.entry(a).or_default().extend(by.filter(|b| *b != a));
        }
        // Lines that would run over each other go out to different places, the shortest first.
        struct Trunk {
            from: Rect,
            to: Vec<Rect>,
            top: f32,
            bottom: f32,
        }
        let mut trunks: Vec<Trunk> = from
            .into_iter()
            .filter(|(_, to)| !to.is_empty())
            .map(|(a, to)| {
                let from = self.spots[a].rect;
                let to: Vec<Rect> = to.into_iter().map(|b| self.spots[b].rect).collect();
                let ends = || to.iter().map(arrives).chain([from.mid()]);
                let top = ends().fold(f32::MAX, f32::min);
                let bottom = ends().fold(f32::MIN, f32::max);
                Trunk {
                    from,
                    to,
                    top,
                    bottom,
                }
            })
            .collect();
        trunks.sort_by(|a, b| (a.bottom - a.top).total_cmp(&(b.bottom - b.top)));
        let mut lanes: Vec<Vec<(f32, f32)>> = Vec::new();
        let mut lane_of = Vec::new();
        for t in &trunks {
            let free = |l: &Vec<(f32, f32)>| {
                l.iter()
                    .all(|(top, bottom)| t.bottom + GAP < *top || *bottom + GAP < t.top)
            };
            let lane = lanes.iter().position(free).unwrap_or_else(|| {
                lanes.push(vec![]);
                lanes.len() - 1
            });
            lanes[lane].push((t.top, t.bottom));
            lane_of.push(lane);
        }
        let apart = match lanes.len() {
            0..=2 => RIGHT.1 - RIGHT.0,
            n => (RIGHT.2 - RIGHT.0) / (n - 1) as f32,
        };
        let with_lanes = trunks.iter().zip(lane_of);
        with_lanes
            .flat_map(|(t, lane)| {
                t.to.iter().map(move |to| Line::Arrow {
                    from: (t.from.x + t.from.w, t.from.mid()),
                    to: (to.x + to.w, arrives(to)),
                    out: RIGHT.0 + apart * lane as f32,
                })
            })
            .collect()
    }
}

/// Where an arrow ends on a box: never on its corner, and never at its middle.
fn arrives(r: &Rect) -> f32 {
    r.y + ARRIVES.min(r.h / 3.)
}
