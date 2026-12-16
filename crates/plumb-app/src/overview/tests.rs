use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, Instant};

use gpui_kit::{
    Entity, Modifiers, MouseButton, Pixels, ScrollDelta, ScrollEvent, TestAppContext,
    VisualTestContext, point, px, size,
};
use plumb_core::Workspace;
use plumb_core::model::{Id, NodeData, Stage};
use plumb_run::{Phase, State};
use plumb_ui::Tone;
use plumb_ui::graph::Line;

use super::whole::{Key, Layout, Rect, SHOWN, What, Whole};
use crate::agents::open;
use crate::app::{Plumb, View};
use crate::present::{Turn, turn_tone};
use crate::testing::{LEDGER, app, at, git, repo, run, settle, stages};

const SHOP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/shopfront");

type App = Entity<Plumb>;

/// The app on the Project view, as large as it opens.
fn project<'a>(root: &Path, cx: &'a mut TestAppContext) -> (App, &'a mut VisualTestContext) {
    let (app, cx) = app(root, View::Project, cx);
    cx.simulate_resize(size(px(1440.), px(900.)));
    settle(cx);
    (app, cx)
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    settle(cx);
}

fn click(cx: &mut VisualTestContext, what: &str) {
    let b = at(cx, what).unwrap_or_else(|| panic!("no {what} on the screen"));
    cx.simulate_click(b.center(), Modifiers::default());
    settle(cx);
}

fn chosen(app: &App, cx: &mut VisualTestContext) -> Option<Key> {
    app.read_with(cx, |app, _| app.overview.chosen.clone())
}

fn whole(app: &App, cx: &mut VisualTestContext) -> std::rc::Rc<Whole> {
    app.update(cx, |app, cx| app.whole(cx)).unwrap()
}

fn node(id: &str) -> Option<Key> {
    Some(Key::Node(id.into()))
}

/// Every file of the shop's intent, as `repo` wants them.
fn shop_files() -> Vec<(String, String)> {
    let mut out = vec![];
    let mut dirs = vec![Path::new(SHOP).join("intent")];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else {
                let rel = p.strip_prefix(SHOP).unwrap().display().to_string();
                out.push((rel, std::fs::read_to_string(p).unwrap()));
            }
        }
    }
    out
}

/// A vision with two missions and the features given: ID, goal line, and the status of its spec
/// (`""` for no spec at all).
fn small(name: &str, features: &[(String, String, &str)]) -> std::path::PathBuf {
    let mut ledger = "# L\n\n| Spec | Status | Since | Evidence |\n|---|---|---|---|\n".to_owned();
    let mut files = vec![(
        "intent/vision.md".to_owned(),
        "# V\n\nWhy.\n\n## Missions\n\n1. **M-ONE** One.\n2. **M-TWO** Two.\n3. **M-LAST** Last.\n\n## Not doing\n\n- This.\n"
            .to_owned(),
    )];
    for (g, m) in [
        ("G-A", "mission: M-ONE"),
        ("G-B", "mission: M-TWO"),
        ("G-LOST", "owner: me"),
    ] {
        files.push((
            format!("intent/goals/{g}.md"),
            format!("---\nid: {g}\nmetric: m\ntarget: t\n{m}\n---\n\n# Goal {g}\n\nA result.\n"),
        ));
    }
    for (id, front, status) in features {
        let spec = match *status {
            "" => String::new(),
            _ => {
                format!("- **{id}-1** It works.\n  - Done when: it does.\n  - Checked by: test a\n")
            }
        };
        if !matches!(*status, "" | "idea") {
            ledger += &format!("| {id}-1 | {status} | 2026-01-01 | PR #1 |\n");
        }
        files.push((
            format!("intent/features/{id}.md"),
            format!(
                "---\nid: {id}\n{front}\n---\n\n# The {id} one\n\nA line.\n\n## Specs\n\n{spec}"
            ),
        ));
    }
    files.push((LEDGER.into(), ledger));
    repo(&format!("project-{name}"), &files)
}

fn feature(id: &str, front: &str, status: &'static str) -> (String, String, &'static str) {
    (id.into(), front.into(), status)
}

/// PROJECT-1. That `plumb show` gives these stages for the shop is checked in plumb-cli.
#[gpui_kit::test]
fn project_matches_the_model(cx: &mut TestAppContext) {
    let root = repo("project-shop", &shop_files());
    let (app, cx) = project(&root, cx);
    let ws = Workspace::open(&root).unwrap();
    let g = ws.graph();
    let w = whole(&app, cx);
    let lay = Layout::new(&w, None);
    let z = app.read_with(cx, |app, _| app.overview.zoom());

    // All that there is, each once.
    let mut want: Vec<Id> = Vec::new();
    for n in &g.nodes {
        let name = match &n.data {
            NodeData::Mission(m) => Some(m.text.clone()),
            NodeData::Vision(_) | NodeData::Goal(_) | NodeData::Feature(_) => n.title.clone(),
            _ => None,
        };
        let Some(name) = name else { continue };
        // On the screen, with its ID and its name.
        let id = &n.id;
        let outside = at(cx, &format!("node-{id}")).unwrap_or_else(|| panic!("no {id}"));
        let inside = at(cx, &format!("{id} is {name}")).unwrap_or_else(|| panic!("no {name}"));
        assert!(outside.contains(&inside.origin), "{id}");
        assert!(outside.contains(&inside.bottom_right()), "{id}");
        // The whole name: there is room for every letter, which here are all 0.6 of the size
        // wide. Cut off after two lines, MISSION-CALM has too little.
        let size = match n.data {
            NodeData::Vision(_) | NodeData::Mission(_) => 15.,
            _ => 14.,
        };
        let letters = px(name.chars().count() as f32 * size * 0.6 * z);
        let lines = (inside.size.height / px(22. * z)).round();
        assert!(inside.size.width * lines >= letters, "{id} is cut off");
        // A mission is as tall as in the design, with no line to spare (LOOK-1).
        if let NodeData::Mission(_) = n.data {
            let tall = ((1. + lines) * 22. + 20.).max(88.) * z;
            let is = f32::from(outside.size.height);
            assert!((is - tall).abs() < 1., "{id} is {is}, not {tall}");
        }
        want.push(id.clone());
    }
    assert_eq!(want.len(), 1 + 3 + 4 + 4);
    let mut are: Vec<Id> = lay
        .spots
        .iter()
        .filter_map(|s| match &s.key {
            Some(Key::Node(id)) => Some(id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(are.len(), lay.spots.len(), "there is something else");
    are.sort();
    want.sort();
    assert_eq!(are, want);
    // No box covers another.
    for (i, a) in lay.spots.iter().enumerate() {
        for b in lay.spots.iter().skip(i + 1) {
            let apart = a.rect.y + a.rect.h <= b.rect.y || b.rect.y + b.rect.h <= a.rect.y;
            assert!(a.column != b.column || apart, "{:?} {:?}", a.key, b.key);
        }
    }

    // Each is in the column of its kind, beside the middle of what it holds.
    let mid = |i: usize| lay.spots[i].rect.y + lay.spots[i].rect.h / 2.;
    for (i, s) in lay.spots.iter().enumerate() {
        let column = match s.what {
            What::Vision => 0,
            What::Mission(_) => 1,
            What::Goal(..) => 2,
            What::Feature(_) | What::More(..) => 3,
        };
        assert_eq!(s.column, column);
        let held = |j: &usize| lay.spots[*j].parent == Some(i);
        let held: Vec<usize> = (0..lay.spots.len()).filter(held).collect();
        if let (Some(a), Some(b)) = (held.first(), held.last()) {
            let middle = (mid(*a) + mid(*b)) / 2.;
            assert!((mid(i) - middle).abs() < 0.1, "{:?}", s.key);
        }
    }
    for heading in ["Vision", "Mission", "Goal", "Feature and its specs"] {
        assert!(at(cx, &format!("heading-{heading}")).is_some());
    }

    // A feature has its first specs, whether each is proven, and how many more there are.
    for (id, state) in [
        ("CHECKOUT-1", "proven"),
        ("CHECKOUT-2", "proven"),
        ("REFERRAL-1", "not yet"),
        ("RETRY-1", "proven"),
        ("RETRY-2", "not yet"),
        ("ADDRESS-2", "proven"),
    ] {
        assert!(at(cx, &format!("{id}: {state}")).is_some(), "{id}");
    }
    assert!(at(cx, "… is 2 more specs").is_some());
    assert!(at(cx, "CHECKOUT-5: proven").is_none());

    // The missions are in the vision's order, and each thing is under the first it serves.
    let top = |cx: &mut VisualTestContext, id: &str| at(cx, &format!("node-{id}")).unwrap().top();
    let missions = ["MISSION-PAID", "MISSION-START", "MISSION-CALM"];
    let tops: Vec<Pixels> = missions.iter().map(|m| top(cx, m)).collect();
    assert!(tops.is_sorted_by(|a, b| a < b), "{tops:?}");
    let under = |id: &str| {
        let s = &lay.spots[lay.at(&Key::Node(id.into())).unwrap()];
        s.parent.and_then(|p| lay.spots[p].key.clone())
    };
    for m in missions {
        assert_eq!(under(m), node("intent/vision.md"));
    }
    for (goal, mission) in [
        ("GROW-ORDERS", "MISSION-PAID"),
        ("FEWER-FAILED", "MISSION-PAID"),
        ("FASTER-SIGNUP", "MISSION-START"),
        ("FEWER-TICKETS", "MISSION-CALM"),
    ] {
        assert_eq!(under(goal), node(mission));
    }
    // With the stage that `plumb show` gives.
    for (id, goal, stage) in [
        ("CHECKOUT", "GROW-ORDERS", "Discussion"),
        ("REFERRAL", "GROW-ORDERS", "Decided"),
        ("RETRY", "FEWER-FAILED", "Discussion"),
        ("SIGNUP", "FASTER-SIGNUP", "Ready"),
    ] {
        assert_eq!(under(id), node(goal));
        let says = shows_stage(cx, id, stage);
        assert!(says.is_some(), "{id} isn't in {stage}");
    }
}

/// The tone a feature's stage is drawn in, when the box says that stage.
fn shows_stage(cx: &mut VisualTestContext, id: &str, label: &str) -> Option<Tone> {
    let tones = [
        Tone::Idea,
        Tone::Agreed,
        Tone::Built,
        Tone::Live,
        Tone::Neutral,
        Tone::Warn,
        Tone::Call,
        Tone::Busy,
        Tone::Rest,
        Tone::Good,
    ];
    let b = at(cx, &format!("node-{id}"))?;
    tones.into_iter().find(|t| {
        at(cx, &format!("{id}: {label} {t:?}"))
            .is_some_and(|p| b.contains(&p.center()) && p.size.width > px(0.))
    })
}

/// PROJECT-1: what serves two things is under the first, and what serves nothing still shows.
#[gpui_kit::test]
fn everything_shows_once(cx: &mut TestAppContext) {
    let root = small(
        "once",
        &[
            feature("BOTH", "goals: [G-B, G-A]", "agreed"),
            feature("WRONG", "goals: [NOWHERE, G-A]", "agreed"),
            feature("ALONE", "goals: []", "agreed"),
            feature("LOST", "goals: [G-LOST]", "agreed"),
        ],
    );
    let (app, cx) = project(&root, cx);
    let w = whole(&app, cx);
    let under = |id: &str| {
        let goals = w
            .missions
            .iter()
            .flat_map(|m| m.goals.iter().map(move |g| (m, g)));
        let mut has = goals.filter(|(_, g)| g.features.iter().any(|f| &*w.features[*f].id == id));
        let (m, g) = has.next().unwrap();
        assert!(has.next().is_none(), "{id} shows twice");
        (
            m.id.as_deref().unwrap_or("-"),
            g.id.as_deref().unwrap_or("-"),
        )
    };
    assert_eq!(under("BOTH"), ("M-TWO", "G-B"));
    assert_eq!(under("WRONG"), ("M-ONE", "G-A"));
    assert_eq!(under("ALONE"), ("-", "-"));
    assert_eq!(under("LOST"), ("-", "G-LOST"));
    for id in ["BOTH", "WRONG", "ALONE", "LOST", "G-LOST", "M-LAST"] {
        assert!(at(cx, &format!("node-{id}")).is_some(), "{id}");
    }
}

/// PROJECT-2.
#[gpui_kit::test]
fn colour_is_whose_turn(cx: &mut TestAppContext) {
    let root = stages("project-turns", |id| match id {
        "EMPTY" | "TALK" | "ARGUE" | "BLOCKED" | "WRONG" => "G-A",
        "HELD" | "FIRST" | "SECOND" | "BUILDS" | "ASKS" => "G-B",
        _ => "G-C",
    });
    let (_, cx) = project(&root, cx);
    // All of it in view.
    keys(cx, "0");
    for (id, stage, turn) in [
        ("TALK", "Discussion", Turn::Yours),
        ("ARGUE", "Discussion", Turn::Yours),
        ("PROVEN", "Accept", Turn::Yours),
        // A question, and checks that failed twice.
        ("ASKS", "Executing · asks you", Turn::Yours),
        ("FAILED", "Checking · asks you", Turn::Yours),
        ("FIRST", "Ready", Turn::Agents),
        ("SECOND", "Ready", Turn::Agents),
        ("BUILDS", "Executing", Turn::Agents),
        ("CHECKS", "Checking", Turn::Agents),
        ("EMPTY", "Idea", Turn::Waiting),
        ("BLOCKED", "Decided", Turn::Waiting),
        ("WRONG", "Decided", Turn::Waiting),
        ("HELD", "Decided", Turn::Waiting),
        ("OVER", "Done", Turn::Done),
    ] {
        // The stage is in words, in the colour of whose turn it is.
        let tone = shows_stage(cx, id, stage);
        assert_eq!(tone, Some(turn_tone(turn)), "{id} in {stage}");
    }
    // Four colours that aren't alike.
    for of in [|t: Tone| t.colors().0, |t: Tone| t.dot()] {
        let colours: BTreeSet<u32> = Turn::ALL.map(|t| of(turn_tone(t))).into();
        assert_eq!(colours.len(), 4);
    }
}

/// PROJECT-3. How it looks is checked by a picture.
#[gpui_kit::test]
fn lines_are_only_to_what_it_needs(cx: &mut TestAppContext) {
    let mut features = vec![
        feature("MID", "goals: [G-A]\nneeds: [FAR, NEAR]", "agreed"),
        feature("NEAR", "goals: [G-A]", "agreed"),
        feature("AFTER", "goals: [G-B]\nneeds: [MID]", "agreed"),
        feature("OTHER", "goals: [G-B]\nneeds: [NEAR]", "agreed"),
    ];
    // FAR is the last of a long list, so it's behind "… more".
    features.extend((0..8).map(|i| feature(&format!("B{i}"), "goals: [G-B]", "idea")));
    features.push(feature("FAR", "goals: [G-B]", "built"));
    let root = small("lines", &features);
    let (app, cx) = project(&root, cx);
    assert!(at(cx, "node-FAR").is_none());
    let w = whole(&app, cx);
    let lines = |chosen: &Option<Key>| {
        let lay = Layout::new(&w, chosen.as_ref());
        let lines = lay.lines(&w, chosen.as_ref());
        let on = |(x, y): (f32, f32)| {
            let mut all = lay.spots.iter();
            let is = |r: &Rect| (r.x == x || r.x + r.w == x) && r.y < y && y < r.y + r.h;
            match all.find(|s| is(&s.rect)).and_then(|s| s.key.clone()) {
                Some(Key::Node(id)) => id.to_string(),
                // For one that its goal has no room for.
                Some(Key::More(_)) => "…".into(),
                None => panic!("a line ends at nothing"),
            }
        };
        let mut ends: Vec<(String, String)> = lines
            .iter()
            .filter_map(|l| match l {
                Line::Arrow { from, to, .. } => Some((on(*from), on(*to))),
                Line::Holds { .. } => None,
            })
            .collect();
        // With a feature chosen no other lines show.
        let is_feature = |k: &Key| matches!(k, Key::Node(id) if w.home.contains_key(id));
        assert_eq!(
            ends.len() < lines.len(),
            !chosen.as_ref().is_some_and(is_feature)
        );
        ends.sort();
        ends
    };
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    // Before that, they go from what isn't done to what waits for it. FAR is done.
    let waits = [pair("MID", "…"), pair("NEAR", "MID"), pair("NEAR", "…")];
    assert_eq!(lines(&None), waits);
    assert_eq!(lines(&node("G-A")), waits);
    // Two that run beside each other are apart.
    let outs = Layout::new(&w, None).lines(&w, None).into_iter();
    let outs: BTreeSet<String> = outs
        .filter_map(|l| match l {
            Line::Arrow { out, .. } => Some(out.to_string()),
            Line::Holds { .. } => None,
        })
        .collect();
    assert_eq!(outs.len(), 2);
    click(cx, "node-MID");
    assert_eq!(chosen(&app, cx), node("MID"));
    assert_eq!(
        lines(&node("MID")),
        [
            pair("AFTER", "MID"),
            pair("MID", "FAR"),
            pair("MID", "NEAR")
        ]
    );
    // What it needs is on the screen now, and still no goal shows more than it may.
    assert!(at(cx, "node-FAR").is_some());
    let lay = Layout::new(&w, node("MID").as_ref());
    let rows = lay
        .spots
        .iter()
        .filter(|s| matches!(s.what, What::Feature(_)));
    assert_eq!(rows.count(), 2 + SHOWN);
    assert_eq!(
        lines(&node("NEAR")),
        [pair("MID", "NEAR"), pair("OTHER", "NEAR")]
    );
    // One without needs has no lines at all, also not the ones that were there before.
    let alone = node("B0");
    let lay = Layout::new(&w, alone.as_ref());
    assert!(lay.lines(&w, alone.as_ref()).is_empty());
}

/// Twenty features of one goal, with something for every turn.
fn twenty() -> Vec<(String, String, &'static str)> {
    let one = |i: usize| {
        let (status, front) = match i {
            0..8 => ("built", "goals: [G-A]"),
            8..11 => ("agreed", "goals: [G-A]\nneeds: [F15]"),
            11..15 => ("agreed", "goals: [G-A]"),
            15..17 => ("idea", "goals: [G-A]"),
            17..19 => ("agreed", "goals: [G-A]"),
            _ => ("", "goals: [G-A]"),
        };
        feature(&format!("F{i}"), front, status)
    };
    (0..20).map(one).collect()
}

/// PROJECT-4.
#[gpui_kit::test]
fn long_lists_are_shortened(cx: &mut TestAppContext) {
    let mut features = twenty();
    features.extend((0..SHOWN).map(|i| feature(&format!("B{i}"), "goals: [G-B]", "agreed")));
    let root = small("long", &features);
    let store = open(&root).unwrap();
    store
        .save(&run("F17", Phase::Accept, State::Waiting))
        .unwrap();
    store
        .save(&run("F18", Phase::Check, State::Failed))
        .unwrap();
    let (app, cx) = project(&root, cx);
    // As tall as the design, so that the whole list is in view.
    cx.simulate_resize(size(px(1440.), px(1400.)));
    settle(cx);

    // At most 6, yours first: the one that asks, the result, then what you discuss.
    let shown = |cx: &mut VisualTestContext| {
        let mut on: Vec<(Pixels, String)> = (0..20)
            .filter_map(|i| Some((at(cx, &format!("node-F{i}"))?.top(), format!("F{i}"))))
            .collect();
        on.sort_by(|a, b| f32::from(a.0).total_cmp(&f32::from(b.0)));
        on.into_iter().map(|(_, id)| id).collect::<Vec<_>>()
    };
    assert_eq!(shown(cx), ["F18", "F17", "F15", "F16", "F11", "F12"]);
    // The whole order has an agent's next, then what waits, and done last.
    let w = whole(&app, cx);
    let order: Vec<Turn> = w
        .goal(&Some("G-A".into()))
        .unwrap()
        .features
        .iter()
        .map(|f| w.features[*f].turn())
        .collect();
    assert!(order.is_sorted(), "{order:?}");
    assert_eq!((order[0], order[19]), (Turn::Yours, Turn::Done));
    // Then the rest in words, under them. A goal with 6 has nothing to shorten.
    let more = at(cx, "more-G-A").unwrap();
    assert!(at(cx, "… 14 more").is_some());
    let goal = w.goal(&Some("G-A".into())).unwrap();
    assert_eq!(w.hidden(goal, &[]), "2 ready, 3 decided, 1 idea, 8 done");
    assert!(more.top() > at(cx, "node-F12").unwrap().top());
    assert!(at(cx, "more-G-B").is_none());

    // It opens the list with all 20.
    assert!(at(cx, "feature-list").is_none());
    click(cx, "more-G-A");
    let list = at(cx, "feature-list").unwrap();
    let listed = |cx: &mut VisualTestContext| {
        let all = (0..20).map(|i| format!("F{i}"));
        all.filter(|id| at(cx, &format!("list-{id}")).is_some_and(|b| list.contains(&b.center())))
            .collect::<Vec<_>>()
    };
    assert_eq!(listed(cx).len(), 20);
    assert_eq!(shown(cx).len(), SHOWN);

    // Search by the ID, the title or the stage.
    cx.simulate_input("the f1 o");
    settle(cx);
    assert_eq!(listed(cx), ["F1"]);
    keys(cx, "cmd-a backspace");
    cx.simulate_input("f1");
    settle(cx);
    assert_eq!(listed(cx).len(), 11);
    // And by stage, together with the words.
    click(cx, "only-Ready");
    assert_eq!(listed(cx), ["F11", "F12", "F13", "F14"]);
    keys(cx, "cmd-a backspace");
    click(cx, "only-Done");
    assert_eq!(listed(cx).len(), 8);
    click(cx, "only-All");
    assert_eq!(listed(cx).len(), 20);

    // One from the list shows in the graph, which still has no more than 6.
    click(cx, "list-F3");
    assert_eq!(chosen(&app, cx), node("F3"));
    let now = shown(cx);
    assert!(
        now.contains(&"F3".to_owned()) && now.len() == SHOWN,
        "{now:?}"
    );
    click(cx, "list-F3");
    keys(cx, "escape");
    assert!(at(cx, "feature-list").is_none());
}

/// PROJECT-4, with the files and the window of its picture: the goal's page opens beside the graph
/// as in `design/factory/project-more.png`.
#[gpui_kit::test]
fn a_goals_page_leaves_the_graph_in_view(cx: &mut TestAppContext) {
    let root = repo("project-more", &shop_files());
    let more = concat!(env!("CARGO_MANIFEST_DIR"), "/shots/project-more.sh");
    let made = std::process::Command::new("bash")
        .arg(more)
        .current_dir(&root)
        .status();
    assert!(made.unwrap().success());
    let (app, cx) = project(&root, cx);
    let outlined = |cx: &mut VisualTestContext| app.read_with(cx, |app, _| app.overview.outlined());
    let legend = |cx: &mut VisualTestContext| {
        // "Lines on the right: what is still waiting for what" is 285 px wide in the design. The
        // letters here are wider than on the screen, so only the room counts.
        let room = at(cx, "legend-says").unwrap().size.width;
        assert!(room >= px(285.), "it's cut off");
    };
    legend(cx);
    let zoom = |cx: &mut VisualTestContext| app.read_with(cx, |app, _| app.overview.zoom());
    let before = zoom(cx);

    app.update_in(cx, |app, w, cx| {
        app.open_list(Some("GROW-ORDERS".into()), w, cx)
    });
    settle(cx);
    // The goal has the white border, and its "… more" hasn't.
    assert_eq!(outlined(cx), node("GROW-ORDERS"));
    // It and what it's under are all in view.
    let graph = at(cx, "graph").unwrap();
    for id in ["intent/vision.md", "MISSION-PAID", "GROW-ORDERS"] {
        let b = at(cx, &format!("node-{id}")).unwrap_or_else(|| panic!("no {id}"));
        assert!(
            graph.contains(&b.origin) && graph.contains(&b.bottom_right()),
            "{id}"
        );
    }
    // So are the starts of its features, with how many more there are.
    let more = at(cx, "… 14 more").unwrap();
    assert!(graph.contains(&more.origin) && graph.contains(&more.bottom_right()));
    legend(cx);

    // A feature chosen in the list has the border, and then the row that opened it.
    click(cx, "list-CHECKOUT");
    assert_eq!(outlined(cx), node("CHECKOUT"));
    keys(cx, "escape");
    assert!(at(cx, "feature-list").is_none());
    assert!((zoom(cx) - before).abs() < 0.001);
    app.update(cx, |app, _| {
        app.overview.chosen = Some(Key::More(Some("GROW-ORDERS".into())))
    });
    assert_eq!(outlined(cx), Some(Key::More(Some("GROW-ORDERS".into()))));
}

/// 500 features: 120 of them under one goal, the rest in fours, so that most are shown at once.
fn many() -> Vec<(String, String)> {
    let mut ledger = "# L\n\n| Spec | Status | Since | Evidence |\n|---|---|---|---|\n".to_owned();
    let mut files = vec![(
        "intent/vision.md".to_owned(),
        "# V\n\nWhy.\n\n## Missions\n\n1. **M-0** One.\n2. **M-1** Two.\n3. **M-2** Three.\n"
            .to_owned(),
    )];
    let goal = |i: usize| if i < 120 { 0 } else { i / 4 };
    let goals: BTreeSet<usize> = (0..500).map(goal).collect();
    for g in goals {
        files.push((
            format!("intent/goals/g{g}.md"),
            format!("---\nid: G-{g}\nmetric: m\ntarget: t\nmission: M-{}\n---\n\n# Goal {g}\n\nA result.\n", g % 3),
        ));
    }
    for i in 0..500 {
        let needs = if i % 5 == 0 {
            String::new()
        } else {
            format!("F{}", i - 1)
        };
        files.push((
            format!("intent/features/f{i}.md"),
            format!(
                "---\nid: F{i}\ngoals: [G-{}]\nneeds: [{needs}]\n---\n\n# Feature {i}\n\nA line.\n\n## Specs\n\n- **F{i}-1** It works.\n  - Done when: it does.\n  - Checked by: test a\n",
                goal(i)
            ),
        ));
        let status = ["built", "agreed", "agreed", "idea"][i / 5 % 4];
        if status != "idea" {
            ledger += &format!("| F{i}-1 | {status} | 2026-01-01 | PR #1 |\n");
        }
    }
    files.push((LEDGER.into(), ledger));
    files
}

/// The middle one, so a machine that is busy for a moment doesn't count.
fn middle(mut all: Vec<Duration>) -> Duration {
    all.sort();
    all[all.len() / 2]
}

/// PROJECT-5, with the budgets of architecture §5.
#[gpui_kit::test]
fn project_stays_fast(cx: &mut TestAppContext) {
    let root = repo("project-fast", &many());
    // It opens: the files and the runs are read, the graph is worked out and it's drawn.
    let began = Instant::now();
    let (app, cx) = project(&root, cx);
    let opened = began.elapsed();
    let w = whole(&app, cx);
    assert_eq!(w.features.len(), 500);
    let first = &w.features[w.missions[0].goals[0].features[0]].id;
    assert!(at(cx, &format!("node-{first}")).is_some());

    // It moves and zooms, with the mouse and the trackpad.
    let place = |app: &App, cx: &mut VisualTestContext| {
        app.read_with(cx, |app, _| (app.overview.at, app.overview.zoom()))
    };
    let middle_of_graph = at(cx, "graph").unwrap().center();
    let mut moves = BTreeMap::new();
    let mut time =
        |what: &'static str, cx: &mut VisualTestContext, f: &dyn Fn(&mut VisualTestContext)| {
            let before = place(&app, cx);
            let began = Instant::now();
            f(cx);
            settle(cx);
            let took = began.elapsed();
            assert_ne!(place(&app, cx), before, "{what} did nothing");
            moves.entry(what).or_insert_with(Vec::new).push(took);
        };
    let scroll = |by: f32, zoom: bool| {
        move |cx: &mut VisualTestContext| {
            cx.simulate_event(ScrollEvent {
                position: middle_of_graph,
                delta: ScrollDelta::Pixels(point(px(0.), px(by))),
                modifiers: Modifiers {
                    platform: zoom,
                    ..Default::default()
                },
                ..Default::default()
            });
        }
    };
    for _ in 0..9 {
        time("scroll", cx, &scroll(-300., false));
    }
    for by in [40., -30., 40., -30., 40.] {
        time("zoom", cx, &scroll(by, true));
    }
    time("drag", cx, &|cx| {
        let (left, none) = (MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_down(middle_of_graph, left, none);
        cx.simulate_mouse_move(middle_of_graph + point(px(0.), px(120.)), left, none);
        cx.simulate_mouse_up(middle_of_graph + point(px(0.), px(120.)), left, none);
    });
    assert_eq!(chosen(&app, cx), None, "a drag chose something");
    // As small as it goes, where the most boxes are in view at once.
    time("fit", cx, &|cx| cx.simulate_keystrokes("0"));
    for _ in 0..9 {
        time("scroll when small", cx, &scroll(-200., false));
    }
    keys(cx, "= = = = = =");

    // Every node, with only the keys: down each column, and through each list.
    let mut steps = Vec::new();
    let mut reached: BTreeSet<Id> = BTreeSet::new();
    let mut lists: BTreeSet<String> = BTreeSet::new();
    let mut press = |cx: &mut VisualTestContext, key: &str| {
        let began = Instant::now();
        keys(cx, key);
        steps.push(began.elapsed());
        let now = chosen(&app, cx);
        if let Some(Key::Node(id)) = &now {
            // It's in view, whatever was walked to.
            let b = at(cx, &format!("node-{id}")).unwrap_or_else(|| panic!("{id} isn't in view"));
            assert!(at(cx, "graph").unwrap().contains(&b.center()), "{id}");
            reached.insert(id.clone());
        }
        now
    };
    assert_eq!(press(cx, "down"), node("intent/vision.md"));
    for _ in 0..3 {
        let mut was = press(cx, "right");
        while press(cx, "up") != was {
            was = chosen(&app, cx);
        }
        loop {
            let now = press(cx, "down");
            if now == was {
                break;
            }
            was = now;
            // Out of a list, the next step down is the row that opened it again.
            if matches!(was, Some(Key::More(_))) && lists.insert(format!("{was:?}")) {
                press(cx, "enter");
                assert!(at(cx, "feature-list").is_some());
                let mut last = None;
                loop {
                    let now = press(cx, "down");
                    if now == last {
                        break;
                    }
                    last = now;
                }
                press(cx, "escape");
                assert!(at(cx, "feature-list").is_none());
                was = chosen(&app, cx);
            }
        }
        // Up again to where the next column begins.
        let mut was = chosen(&app, cx);
        loop {
            let now = press(cx, "up");
            if now == was {
                break;
            }
            was = now;
        }
    }
    let mut all: BTreeSet<Id> = w.features.iter().map(|f| f.id.clone()).collect();
    all.extend(w.missions.iter().filter_map(|m| m.id.clone()));
    let goals = w.missions.iter().flat_map(|m| &m.goals);
    all.extend(goals.filter_map(|g| g.id.clone()));
    all.insert("intent/vision.md".into());
    assert_eq!(
        all.difference(&reached).collect::<Vec<_>>(),
        Vec::<&Id>::new()
    );

    assert_eq!(lists.len(), 1);
    println!("500 features: opens in {opened:?}");
    assert!(opened < Duration::from_millis(300), "opens in {opened:?}");
    moves.insert("step", steps);
    for (what, all) in moves {
        let took = middle(all);
        println!("{what}: {took:?}");
        assert!(took < Duration::from_millis(50), "{what} takes {took:?}");
    }

    // Enter opens what is chosen, whatever it is: in the graph and in a list.
    let opens = |app: &App, cx: &mut VisualTestContext| {
        let file = app.read_with(cx, |app, _| {
            let tab = app.tabs.get(app.active);
            let open = app.view == View::Read;
            tab.filter(|_| open).map(|t| t.path.clone())
        });
        app.update(cx, |app, cx| app.set_view(View::Project, cx));
        settle(cx);
        file.unwrap_or_else(|| panic!("nothing opened"))
    };
    keys(cx, "escape right enter");
    assert_eq!(opens(&app, cx), "intent/vision.md");
    keys(cx, "right enter");
    assert_eq!(opens(&app, cx), "intent/vision.md");
    keys(cx, "right enter");
    assert_eq!(opens(&app, cx), "intent/goals/g0.md");
    keys(cx, "right");
    let Some(Key::Node(id)) = chosen(&app, cx) else {
        panic!("no feature");
    };
    // A feature opens as its page, and its file from there (PAGE-1).
    keys(cx, "enter");
    assert!(at(cx, &format!("page-{id}")).is_some());
    cx.dispatch_action(crate::app::ToggleSource);
    settle(cx);
    let file = format!("intent/features/{}.md", id.to_lowercase());
    assert_eq!(opens(&app, cx), file);
    keys(cx, "escape down down down down down down enter");
    cx.simulate_input("F119");
    settle(cx);
    keys(cx, "enter");
    assert!(at(cx, "page-F119").is_some());
}

/// PROJECT-6, the buttons and the keys. A real build that goes on is checked in plumb-cli.
#[gpui_kit::test]
fn missions_can_be_reordered(cx: &mut TestAppContext) {
    let root = small(
        "order",
        &[
            feature("ONE", "goals: [G-A]", "agreed"),
            feature("TWO", "goals: [G-B]", "agreed"),
            feature("BUILDS", "goals: [G-A]", "agreed"),
        ],
    );
    let store = open(&root).unwrap();
    let builds = run("BUILDS", Phase::Build, State::Working);
    store.save(&builds).unwrap();
    let file = root.join("intent/vision.md");
    let read = || std::fs::read_to_string(&file).unwrap();
    // As `plumb next` gives it.
    let next = || {
        let ws = Workspace::open(&root).unwrap();
        let mut g = ws.graph().clone();
        store.overlay(&mut g).unwrap();
        let ready = plumb_core::stage::next(&g).ready.into_iter();
        ready.map(|r| r.id.to_string()).collect::<Vec<_>>()
    };
    let (app, cx) = project(&root, cx);
    let before = read();
    assert_eq!(next(), ["ONE", "TWO"]);
    // The first can't go up, nor the last down.
    assert!(at(cx, "up-M-ONE").is_none() && at(cx, "down-M-LAST").is_none());

    // With the vision chosen they are in a list beside the graph, with the same buttons.
    assert!(at(cx, "mission-order").is_none());
    click(cx, "node-intent/vision.md");
    let list = at(cx, "mission-order").unwrap();
    assert!(list.contains(&at(cx, "first-M-TWO").unwrap().center()));
    click(cx, "first-M-ONE");
    assert_eq!(read(), before);
    click(cx, "later-M-ONE");
    assert_eq!(next(), ["TWO", "ONE"]);
    click(cx, "later-M-TWO");
    assert_eq!(read(), before);
    keys(cx, "escape");
    assert!(at(cx, "mission-order").is_none());
    assert_eq!(chosen(&app, cx), None);

    click(cx, "up-M-TWO");
    let swapped = before.replace(
        "1. **M-ONE** One.\n2. **M-TWO** Two.",
        "1. **M-TWO** Two.\n2. **M-ONE** One.",
    );
    assert_eq!(read(), swapped);
    assert_eq!(next(), ["TWO", "ONE"]);
    assert_eq!(git(&root, &["status", "--porcelain"]), "");
    assert_eq!(
        git(&root, &["diff", "--name-only", "HEAD~1"]),
        "intent/vision.md\n"
    );
    // It's on the screen too.
    let tops = ["M-TWO", "M-ONE", "M-LAST"].map(|m| at(cx, &format!("node-{m}")).unwrap().top());
    assert!(tops.is_sorted(), "{tops:?}");
    // The build isn't touched.
    assert_eq!(store.load("BUILDS.1").unwrap(), builds);
    let w = whole(&app, cx);
    let runs = w.features.iter().find(|f| &*f.id == "BUILDS").unwrap();
    assert_eq!(runs.stage, Stage::Executing);

    // With the keys it goes back.
    click(cx, "node-M-TWO");
    keys(cx, "alt-down");
    assert_eq!(read(), before);
    assert_eq!(next(), ["ONE", "TWO"]);
    assert_eq!(chosen(&app, cx), node("M-TWO"));

    // It doesn't commit what the owner is in the middle of, and says so.
    std::fs::write(&file, before.replace("Why.", "Because.")).unwrap();
    keys(cx, "alt-up");
    assert!(at(cx, "refused").is_some());
    assert_eq!(read(), before.replace("Why.", "Because."));
}
