//! What the tests of the views that show runs share: a repo on `main` with its own state folder,
//! the app on it, and a run to put there.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gpui_kit::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext};
use plumb_run::store::{Hold, now};
use plumb_run::{Phase, Question, Run, State};

use crate::app::{Plumb, View};

pub const LEDGER: &str = "intent/_foundation/status.md";
/// The waiting ideas in [`stages`].
pub const NINE: usize = 9;

pub fn git(root: &Path, args: &[&str]) -> String {
    let mut git = std::process::Command::new("git");
    let out = git.arg("-C").arg(root).args(args).output().unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "git {args:?}: {said}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// A repo with these files, committed on `main`.
pub fn repo(name: &str, files: &[(impl AsRef<str>, impl AsRef<str>)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("plumb-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.join("repo");
    for (path, text) in files {
        let p = root.join(path.as_ref());
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text.as_ref()).unwrap();
    }
    let root = root.canonicalize().unwrap();
    git(&root, &["init", "-q", "--template=", "-b", "main"]);
    git(&root, &["config", "user.name", "Owner"]);
    git(&root, &["config", "user.email", "owner@example.com"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "Start"]);
    root
}

/// The app itself on that repo, with a view open.
pub fn app<'a>(
    root: &Path,
    view: View,
    cx: &'a mut TestAppContext,
) -> (Entity<Plumb>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        plumb_ui::theme::init(cx);
    });
    let root = root.to_owned();
    let (app, cx) = cx.add_window_view(|w, cx| Plumb::new(Some(root), w, cx));
    app.update(cx, |app, cx| app.set_view(view, cx));
    settle(cx);
    (app, cx)
}

pub fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.refresh();
        let _ = w.draw(cx);
    });
}

/// A feature's first run. Nothing works on it.
pub fn run(feature: &str, phase: Phase, state: State) -> Run {
    Run {
        feature: feature.into(),
        title: feature.into(),
        n: 1,
        named: false,
        phase,
        state,
        step: String::new(),
        base: String::new(),
        started: 0,
        worked: 125,
        since: None,
        heard: 0,
        limit_from: 0,
        session: None,
        tell: vec![],
        words: vec![],
        checked: String::new(),
        tries: vec![],
        by_pause: false,
    }
}

/// A repo with something in every stage, also the ones that only a run or a hold gives, and more
/// waiting ideas than a column shows. `goal_of` gives the goal of each feature.
pub fn stages(name: &str, goal_of: fn(&str) -> &'static str) -> PathBuf {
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
            "---\nid: {id}\ngoals: [{}]\nneeds: [{needs}]\n---\n\n# The {id} one\n\nA line.\n\n## Specs\n\n",
            goal_of(id)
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
    files.push((
        "intent/vision.md".into(),
        "# V\n\nWhy.\n\n## Missions\n\n1. **M-ONE** One.\n2. **M-TWO** Two.\n".into(),
    ));
    for (g, m) in [("G", "ONE"), ("G-A", "ONE"), ("G-B", "TWO"), ("G-C", "TWO")] {
        files.push((
            format!("intent/goals/{g}.md"),
            format!(
                "---\nid: {g}\nmetric: m\ntarget: t\nmission: M-{m}\n---\n\n# {g}\n\nA result.\n"
            ),
        ));
    }
    let root = repo(name, &files);

    let store = crate::agents::open(&root).unwrap();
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
        done: Default::default(),
    };
    store
        .save_holds(&BTreeMap::from([("HELD".to_owned(), hold)]))
        .unwrap();
    root
}

/// Where something is on the screen, when it's there.
pub fn at(cx: &mut VisualTestContext, what: &str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(Box::leak(what.to_owned().into_boxed_str()))
}
