//! M1 acceptance: `examples/shopfront` gives exactly the issues in `expected-issues.json`,
//! compared as a set on code, severity, file, line, col and ids (format-spec §11.13).
//! Plus: the graph snapshot, determinism, and the never-panic sweep.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use plumb_core::Workspace;
use plumb_core::file::parse_file;
use serde_json::Value;

fn shopfront() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront")
}

type Key = (String, String, String, u64, u64, Vec<String>);

fn key(v: &Value) -> Key {
    let s = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
    let n = |k: &str| v[k].as_u64().unwrap_or_default();
    let ids = v["ids"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|i| i.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    (
        s("code"),
        s("severity"),
        s("file"),
        n("line"),
        n("col"),
        ids,
    )
}

#[test]
fn lint_matches_expected_issues() {
    let expected: Value = serde_json::from_str(
        &std::fs::read_to_string(shopfront().join("expected-issues.json")).unwrap(),
    )
    .unwrap();
    let want: BTreeSet<Key> = expected["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(key)
        .collect();

    let ws = Workspace::open(&shopfront()).unwrap();
    let got_json = serde_json::to_value(&ws.graph().issues).unwrap();
    let got: BTreeSet<Key> = got_json.as_array().unwrap().iter().map(key).collect();

    let missing: Vec<_> = want.difference(&got).collect();
    let extra: Vec<_> = got.difference(&want).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "missing: {missing:#?}\nextra: {extra:#?}"
    );
    assert_eq!(ws.graph().issues.len(), 9);
}

/// Golden file for `plumb graph --json`. Set PLUMB_BLESS=1 to rewrite it after reviewing a change.
#[test]
fn graph_snapshot() {
    let ws = Workspace::open(&shopfront()).unwrap();
    let json = serde_json::to_string_pretty(ws.graph()).unwrap() + "\n";
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots/shopfront-graph.json");
    if std::env::var_os("PLUMB_BLESS").is_some() {
        std::fs::create_dir_all(golden.parent().unwrap()).unwrap();
        std::fs::write(&golden, &json).unwrap();
    }
    let want = std::fs::read_to_string(&golden)
        .expect("no snapshot yet: run `PLUMB_BLESS=1 cargo test -p plumb-core --test shopfront`");
    assert!(
        json == want,
        "graph changed; review it, then re-run with PLUMB_BLESS=1"
    );
}

#[test]
fn output_is_deterministic_and_location_independent() {
    let a = serde_json::to_string(Workspace::open(&shopfront()).unwrap().graph()).unwrap();
    let b = serde_json::to_string(Workspace::open(&shopfront()).unwrap().graph()).unwrap();
    assert_eq!(a, b);

    let copy = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shopfront-copy");
    let _ = std::fs::remove_dir_all(&copy);
    copy_dir(&shopfront(), &copy);
    let c = serde_json::to_string(Workspace::open(&copy).unwrap().graph()).unwrap();
    assert_eq!(a, c);
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

/// PARSE-2: every truncation of every fixture file parses without a panic.
#[test]
fn never_panics_on_truncated_files() {
    let ws = Workspace::open(&shopfront()).unwrap();
    let config = ws.config().clone();
    let mut parsed = 0;
    for f in ws.files() {
        let text = ws.text(&f.path).unwrap_or_default();
        for (cut, _) in text.char_indices() {
            let _ = parse_file(&f.path, &text[..cut], &config);
            parsed += 1;
        }
    }
    assert!(parsed > 1000);
}

/// VISION-1: the vision, three missions in the written order, and what we won't do.
#[test]
fn vision_is_read() {
    let ws = Workspace::open(&shopfront()).unwrap();
    let g = serde_json::to_value(ws.graph()).unwrap();
    let node = |kind: &str| {
        g["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n["kind"] == kind)
            .cloned()
            .collect::<Vec<_>>()
    };
    let v = &node("vision")[0];
    assert!(v["summary"].as_str().unwrap().starts_with("Anyone can buy"));
    assert_eq!(
        v["missions"],
        serde_json::json!(["MISSION-PAID", "MISSION-START", "MISSION-CALM"])
    );
    assert_eq!(v["not_doing"].as_array().unwrap().len(), 2);
    let orders: Vec<_> = node("mission").iter().map(|m| m["order"].clone()).collect();
    assert_eq!(orders, [1, 2, 3]);
}
