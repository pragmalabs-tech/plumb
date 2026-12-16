//! What the tests of the views that show runs share: a repo on `main` with its own state folder,
//! the app on it, and a run to put there.

use std::path::{Path, PathBuf};

use gpui_kit::{Entity, TestAppContext, VisualTestContext};
use plumb_run::{Phase, Run, State};

use crate::app::{Plumb, View};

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
    }
}
