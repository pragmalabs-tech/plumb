//! The board has every feature where `plumb show` has it (BOARD-1). The screen is checked in
//! plumb-app.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use plumb_core::Workspace;
use plumb_core::model::NodeData;
use plumb_run::board::{STAGES, board};
use plumb_run::store::Hold;
use plumb_run::{Run, Store};

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (p, to) = (e.path(), to.join(e.file_name()));
        if p.is_dir() {
            copy_dir(&p, &to);
        } else {
            std::fs::copy(&p, &to).unwrap();
        }
    }
}

fn run(feature: &str, phase: &str, is: &str) -> Run {
    let json = serde_json::json!({
        "feature": feature, "title": "", "n": 1, "phase": phase, "state": {"is": is},
        "step": "", "base": "", "started": 0, "worked": 0, "since": null, "heard": 0,
        "limit_from": 0, "session": null, "tell": [],
    });
    serde_json::from_value(json).unwrap()
}

#[test]
fn every_feature_has_one_column() {
    let dir = std::env::temp_dir().join("plumb-board-show");
    let _ = std::fs::remove_dir_all(&dir);
    let (root, state) = (dir.join("shop"), dir.join("state"));
    let shop = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront");
    copy_dir(&shop, &root);
    let git = Command::new("git")
        .args(["init", "-q", "--template="])
        .arg(&root)
        .status();
    assert!(git.unwrap().success());

    let write = |path: &str, text: String| {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    let ledger = root.join("intent/_foundation/status.md");
    let mut rows = std::fs::read_to_string(&ledger)
        .unwrap()
        .trim_end()
        .to_owned();
    for (id, status) in [
        ("EMPTY", ""),
        ("HELD", "agreed"),
        ("FREE", "agreed"),
        ("BUILDS", "agreed"),
        ("STOPPED", "agreed"),
        ("CHECKS", "agreed"),
        ("PROVEN", "agreed"),
        ("OVER", "built"),
    ] {
        let spec = if status.is_empty() {
            String::new()
        } else {
            rows += &format!("\n| {id}-1 | {status} | 2026-12-01 | PR #1 |");
            format!("- **{id}-1** It works.\n  - Done when: it does.\n  - Checked by: test a\n")
        };
        write(
            &format!("intent/features/{id}.md"),
            format!(
                "---\nid: {id}\ngoals: [GROW-ORDERS]\n---\n\n# {id}\n\nA line.\n\n## Specs\n\n{spec}"
            ),
        );
    }
    std::fs::write(&ledger, rows + "\n").unwrap();
    for (id, end) in [
        ("WAITS", ""),
        ("TAKEN", "became: OVER\n"),
        ("GONE", "dropped: no\n"),
    ] {
        write(
            &format!("intent/ideas/{id}.md"),
            format!("---\nid: IDEA-{id}\ndate: 2026-12-01\n{end}---\n\nA thought.\n"),
        );
    }

    let store = Store::open_in(&root, &state).unwrap();
    for r in [
        run("BUILDS", "build", "working"),
        run("STOPPED", "build", "stopped"),
        run("CHECKS", "check", "working"),
        run("PROVEN", "accept", "waiting"),
    ] {
        store.save(&r).unwrap();
    }
    let hold = Hold {
        why: "It's pointless now.".into(),
        lifted: false,
        done: Default::default(),
    };
    store
        .save_holds(&BTreeMap::from([("HELD".to_owned(), hold)]))
        .unwrap();

    let ws = Workspace::open(&root).unwrap();
    let columns = board(ws.graph().clone(), Some(&store), |_| false).unwrap();
    assert_eq!(columns.iter().map(|c| c.stage).collect::<Vec<_>>(), STAGES);
    let mut waiting = 0;
    for n in &ws.graph().nodes {
        let show = match &n.data {
            NodeData::Feature(_) | NodeData::Idea(_) => {
                let out = Command::new(env!("CARGO_BIN_EXE_plumb"))
                    .args(["show", &n.id])
                    .arg(&root)
                    .env("PLUMB_STATE_DIR", &state)
                    .output()
                    .unwrap();
                String::from_utf8(out.stdout).unwrap()
            }
            _ => continue,
        };
        let stage: Vec<&str> = show
            .lines()
            .filter_map(|l| l.strip_prefix("Stage: "))
            .collect();
        let on: Vec<&str> = columns
            .iter()
            .flat_map(|c| c.cards.iter().map(|card| (c.stage.as_str(), card)))
            .filter(|(_, card)| card.id == n.id)
            .map(|(stage, _)| stage)
            .collect();
        assert_eq!(on, stage, "{}: {show}", n.id);
        // Only an idea that has ended is nowhere.
        let ended = matches!(&*n.id, "IDEA-TAKEN" | "IDEA-GONE");
        assert_eq!(on.len(), usize::from(!ended), "{}", n.id);
        waiting += on.len();
    }
    // Nothing else is on it, and every column was tried.
    assert_eq!(
        columns.iter().map(|c| c.cards.len()).sum::<usize>(),
        waiting
    );
    for c in &columns {
        assert!(!c.cards.is_empty(), "nothing is in {:?}", c.stage);
    }
}

/// PROJECT-1: these are the stages the Project view is checked against in plumb-app.
#[test]
fn project_matches_the_model() {
    let shop = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront");
    for (id, stage) in [
        ("CHECKOUT", "Discussion"),
        ("REFERRAL", "Decided"),
        ("RETRY", "Discussion"),
        ("SIGNUP", "Ready"),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_plumb"))
            .args(["show", id])
            .arg(&shop)
            .output()
            .unwrap();
        let show = String::from_utf8(out.stdout).unwrap();
        assert!(show.contains(&format!("Stage: {stage}\n")), "{show}");
    }
}
