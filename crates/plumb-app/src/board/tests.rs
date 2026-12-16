use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{
    Bounds, Entity, Modifiers, MouseButton, Pixels, TestAppContext, VisualTestContext, px,
};
use plumb_run::board::STAGES;
use plumb_run::store::{Hold, now};
use plumb_run::{Phase, Question, State};

use super::{LONG, Plumb, View};
use crate::agents::open;
use crate::testing::{self, app, git, run, settle};

const LEDGER: &str = "intent/_foundation/status.md";
const NINE: usize = 9;

/// A repo with something in every stage, also the ones that only a run or a hold gives, and more
/// waiting ideas than a column shows.
fn repo(name: &str) -> PathBuf {
    let mut files: Vec<(String, String)> = Vec::new();
    let mut ledger = "# L\n\n| Spec | Status | Since | Evidence |\n|---|---|---|---|\n".to_owned();
    // The feature, its needs, and the status of each spec.
    let features: [(&str, &str, &[&str]); 14] = [
        ("EMPTY", "", &[]),
        ("TALK", "", &["agreed", "idea"]),
        ("ARGUE", "", &["idea", "idea", "idea"]),
        ("BLOCKED", "FIRST, TALK", &["agreed"]),
        ("WRONG", "", &["agreed"]),
        ("HELD", "", &["agreed"]),
        ("FIRST", "", &["agreed"]),
        ("SECOND", "", &["agreed"]),
        ("BUILDS", "", &["agreed"]),
        ("ASKS", "", &["agreed"]),
        ("CHECKS", "", &["agreed"]),
        ("FAILED", "", &["agreed"]),
        ("PROVEN", "", &["agreed"]),
        ("OVER", "", &["built"]),
    ];
    for (id, needs, specs) in features {
        let mut text = format!(
            "---\nid: {id}\ngoals: [G]\nneeds: [{needs}]\n---\n\n# The {id} one\n\nA line.\n\n## Specs\n\n"
        );
        for (i, status) in specs.iter().enumerate() {
            let i = i + 1;
            text += &format!(
                "- **{id}-{i}** It works.\n  - Done when: it does.\n  - Checked by: test a\n"
            );
            if id == "WRONG" {
                text += "  - Design: nowhere\n";
            }
            if *status != "idea" {
                ledger += &format!("| {id}-{i} | {status} | 2026-01-0{i} | PR #1 |\n");
            }
        }
        files.push((format!("intent/features/{}.md", id.to_lowercase()), text));
    }
    for i in 1..=NINE {
        files.push((
            format!("intent/ideas/{i}.md"),
            format!("---\nid: IDEA-{i}\ndate: 2026-01-0{i}\n---\n\nThought {i}.\n"),
        ));
    }
    for (id, end) in [("IDEA-TAKEN", "became: OVER"), ("IDEA-GONE", "dropped: no")] {
        files.push((
            format!("intent/ideas/{id}.md"),
            format!("---\nid: {id}\ndate: 2026-01-01\n{end}\n---\n\nAnother.\n"),
        ));
    }
    files.push((LEDGER.into(), ledger));
    let root = testing::repo(&format!("board-{name}"), &files);

    let store = open(&root).unwrap();
    let mut builds = run("BUILDS", Phase::Build, State::Working);
    builds.step = "Edit cart.ts".into();
    builds.since = Some(now() - 10 * 60);
    let mut checks = run("CHECKS", Phase::Check, State::Working);
    checks.step = "test a".into();
    checks.since = Some(now());
    checks.worked = 0;
    let asks = State::Asks(Question {
        question: "Which colour?".into(),
        ..Question::default()
    });
    for r in [
        builds,
        checks,
        run("ASKS", Phase::Build, asks),
        run("FAILED", Phase::Check, State::Failed),
        run("PROVEN", Phase::Accept, State::Waiting),
    ] {
        store.save(&r).unwrap();
    }
    let hold = Hold {
        why: "It changes the same screen as FIRST.".into(),
        lifted: false,
    };
    store
        .save_holds(&BTreeMap::from([("HELD".to_owned(), hold)]))
        .unwrap();
    root
}

/// Where something is on the screen, when it's there.
fn at(cx: &mut VisualTestContext, what: &str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(Box::leak(what.to_owned().into_boxed_str()))
}

/// The columns on the screen that have this card, by where both are.
fn columns_of(cx: &mut VisualTestContext, id: &str) -> Vec<&'static str> {
    let Some(card) = at(cx, &format!("card-{id}")) else {
        return vec![];
    };
    STAGES
        .iter()
        .map(|s| s.as_str())
        .filter(|s| {
            let column = at(cx, &format!("column-{s}")).unwrap_or_else(|| panic!("no column {s}"));
            column.contains(&card.center())
        })
        .collect()
}

fn counts(cx: &mut VisualTestContext, want: [(&str, usize); 8]) {
    for (stage, n) in want {
        assert!(
            at(cx, &format!("count-{stage}-{n}")).is_some(),
            "{stage} doesn't say {n}"
        );
    }
}

/// BOARD-1, the screen. That each column is the one `plumb show` gives is checked in plumb-cli.
#[gpui_kit::test]
fn every_feature_has_one_column(cx: &mut TestAppContext) {
    let root = repo("columns");
    let (_, cx) = app(&root, View::Board, cx);
    // In order, side by side.
    let lefts: Vec<Pixels> = STAGES
        .iter()
        .map(|s| at(cx, &format!("column-{}", s.as_str())).unwrap().left())
        .collect();
    assert!(lefts.is_sorted_by(|a, b| a < b), "{lefts:?}");

    let features = [
        ("EMPTY", "Idea"),
        ("TALK", "Discussion"),
        ("ARGUE", "Discussion"),
        ("BLOCKED", "Decided"),
        ("WRONG", "Decided"),
        ("HELD", "Decided"),
        ("FIRST", "Ready"),
        ("SECOND", "Ready"),
        ("BUILDS", "Executing"),
        ("ASKS", "Executing"),
        ("CHECKS", "Checking"),
        ("FAILED", "Checking"),
        ("PROVEN", "Accept"),
        ("OVER", "Done"),
    ];
    let all = [
        ("Idea", NINE + 1),
        ("Discussion", 2),
        ("Decided", 3),
        ("Ready", 2),
        ("Executing", 2),
        ("Checking", 2),
        ("Accept", 1),
        ("Done", 1),
    ];
    counts(cx, all);

    // Only the long column ends in "… more", under the cards it shows.
    let ideas: Vec<String> = (1..=NINE).map(|i| format!("IDEA-{i}")).collect();
    let in_idea = |cx: &mut VisualTestContext| {
        let ids = ideas.iter().map(String::as_str).chain(["EMPTY"]);
        ids.filter(|id| columns_of(cx, id) == ["Idea"]).count()
    };
    assert_eq!(in_idea(cx), LONG);
    for s in STAGES {
        let more = at(cx, &format!("more-{}", s.as_str()));
        assert_eq!(more.is_some(), s.as_str() == "Idea", "{s:?}");
    }
    let more = at(cx, "more-Idea").unwrap();
    for id in ideas.iter().map(String::as_str).chain(["EMPTY"]) {
        if let Some(card) = at(cx, &format!("card-{id}")) {
            assert!(card.bottom() <= more.top(), "{id} is under “… more”");
        }
    }
    // It gives the rest.
    cx.simulate_click(more.center(), Modifiers::default());
    settle(cx);
    assert_eq!(in_idea(cx), NINE + 1);
    for (id, stage) in features {
        assert_eq!(columns_of(cx, id), [stage], "{id}");
    }
    counts(cx, all);
    for ended in ["IDEA-TAKEN", "IDEA-GONE"] {
        assert!(columns_of(cx, ended).is_empty(), "{ended} doesn't wait");
    }
}

/// BOARD-2.
#[gpui_kit::test]
fn cards_say_why(cx: &mut TestAppContext) {
    let root = repo("says");
    let (app, cx) = app(&root, View::Board, cx);
    for (id, says) in [
        // Now: the step and the time.
        ("BUILDS", "Building · Edit cart.ts · 12 min"),
        ("CHECKS", "Checking · test a · under 1 min"),
        // It's the owner's turn.
        ("ASKS", "Asks you: Which colour?"),
        ("FAILED", "Asks you: it failed its checks twice"),
        ("PROVEN", "Built, waits for you"),
        // What it waits for.
        (
            "HELD",
            "Held by the Master: It changes the same screen as FIRST.",
        ),
        ("BLOCKED", "Waits for FIRST, TALK"),
        ("WRONG", "Waits for a fix of broken-link in WRONG-1"),
        ("TALK", "Waits for you to agree TALK-2"),
        ("ARGUE", "Waits for you to agree 3 specs"),
        ("EMPTY", "Waits for its first spec"),
        ("FIRST", "Next to build"),
        ("SECOND", "Comes after FIRST"),
        ("OVER", "Done 2026-01-01"),
        ("IDEA-1", "Waits for a feature"),
    ] {
        let card = at(cx, &format!("card-{id}")).unwrap_or_else(|| panic!("no card {id}"));
        let line = at(cx, &format!("{id}: {says}"))
            .unwrap_or_else(|| panic!("{id} says {:?}", said(&app, cx, id)));
        assert!(line.size.height > px(0.), "{id}");
        assert!(card.contains(&line.center()), "{id}");
    }
    // Only the two that ask stand out.
    let asks: Vec<String> = app.read_with(cx, |app, _| {
        let all = app.board.columns.iter().flatten().flat_map(|c| &c.cards);
        all.filter(|c| c.asks).map(|c| c.id.to_string()).collect()
    });
    assert_eq!(asks, ["ASKS", "FAILED"]);

    // While the Master looks nothing is begun, and the card says that it does.
    let store = open(&root).unwrap();
    let mut looks = run("FIRST", Phase::Master, State::Working);
    looks.step = "Read cart.ts".into();
    looks.since = Some(now());
    store.save(&looks).unwrap();
    // A worker that is gone doesn't count as building.
    let mut gone = store.load("BUILDS.1").unwrap();
    gone.since = None;
    store.save(&gone).unwrap();
    cx.executor().advance_clock(Duration::from_secs(1));
    settle(cx);
    assert_eq!(
        said(&app, cx, "FIRST"),
        "The Master looks · Read cart.ts · 2 min"
    );
    assert_eq!(said(&app, cx, "BUILDS"), "Broke off");
}

fn said(app: &Entity<Plumb>, cx: &mut VisualTestContext, id: &str) -> String {
    app.read_with(cx, |app, _| {
        let mut all = app.board.columns.iter().flatten().flat_map(|c| &c.cards);
        all.find(|c| &*c.id == id)
            .map(|c| c.says.clone())
            .unwrap_or_default()
    })
}

fn run_file(root: &Path) -> String {
    let store = open(root).unwrap();
    let run = store.load("BUILDS.1").unwrap();
    std::fs::read_to_string(store.dir(&run).join("run.json")).unwrap()
}

/// BOARD-3.
#[gpui_kit::test]
fn cards_follow_the_run(cx: &mut TestAppContext) {
    let root = repo("moves");
    let (app, cx) = app(&root, View::Board, cx);
    assert_eq!(columns_of(cx, "BUILDS"), ["Executing"]);

    // The worker writes that it checks now. Nothing is pressed, and no second passes.
    let store = open(&root).unwrap();
    let mut r = store.load("BUILDS.1").unwrap();
    r.phase = Phase::Check;
    store.save(&r).unwrap();
    cx.executor().advance_clock(Duration::from_millis(900));
    settle(cx);
    assert_eq!(columns_of(cx, "BUILDS"), ["Checking"]);

    // It goes on looking, and a change in the files moves a card too.
    r.phase = Phase::Accept;
    r.rest(State::Waiting, 0);
    store.save(&r).unwrap();
    cx.executor().advance_clock(Duration::from_millis(900));
    settle(cx);
    assert_eq!(columns_of(cx, "BUILDS"), ["Accept"]);
    let project = app.read_with(cx, |app, _| app.project.clone()).unwrap();
    let ledger = std::fs::read_to_string(root.join(LEDGER)).unwrap();
    let more = format!("{ledger}| FIRST-1 | built | 2026-01-09 | PR #2 |\n");
    project
        .update(cx, |p, cx| p.save(LEDGER, more, cx))
        .unwrap();
    settle(cx);
    assert_eq!(columns_of(cx, "FIRST"), ["Done"]);

    // Dragging a card to any other column does nothing: not while it's dragged, not after.
    let files = || (run_file(&root), git(&root, &["status", "--porcelain"]));
    let before = files();
    let card = at(cx, "card-SECOND").unwrap();
    for to in STAGES.iter().map(|s| s.as_str()).filter(|s| *s != "Ready") {
        let to = at(cx, &format!("column-{to}")).unwrap().center();
        let (left, none) = (MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_down(card.center(), left, none);
        for p in [card.center() + gpui_kit::point(px(9.), px(9.)), to] {
            cx.simulate_mouse_move(p, left, none);
            settle(cx);
            assert_eq!(at(cx, "card-SECOND"), Some(card));
        }
        cx.simulate_mouse_up(to, left, none);
        cx.executor().advance_clock(Duration::from_secs(1));
        settle(cx);
        assert_eq!(at(cx, "card-SECOND"), Some(card));
        assert_eq!(columns_of(cx, "SECOND"), ["Ready"]);
    }
    assert_eq!(files(), before);
    assert!(app.read_with(cx, |app, _| app.view == View::Board));
}
