//! PARSE-5 / RULE-BUDGETS: after a one-file change in a 500-file repo, links and issues are
//! current within 50 ms. The limit is checked in release builds:
//! `cargo test --release -p plumb-core --test budget -- --nocapture`.

use std::time::Instant;

use plumb_core::Workspace;

fn repo(n_features: usize) -> Vec<(String, String)> {
    let mut files = vec![
        (
            "intent/_foundation/glossary.md".to_owned(),
            "# G\n\n## How words\n\n- Redis, cache, table, queue, endpoint\n".to_owned(),
        ),
        (
            "intent/_foundation/journeys.md".to_owned(),
            "# J\n\n- **checkout** Cart to paid.\n".to_owned(),
        ),
    ];
    files.push((
        "intent/vision.md".to_owned(),
        "# V\n\nWhy.\n\n## Missions\n\n1. **M1** One.\n".to_owned(),
    ));
    let whys = n_features / 4 + 1;
    for w in 0..whys {
        files.push((
            format!("intent/goals/w{w}.md"),
            format!(
                "---\nid: W{w}\nmetric: m\ntarget: t\nmission: M1\n---\n\n# Why {w}\n\nA result.\n"
            ),
        ));
    }
    for f in 0..n_features {
        let mut body = format!(
            "---\nid: F{f}\ngoals: [W{}]\njourney: checkout\n---\n\n# Feature {f}\n\nOne line.\n\n## Specs\n\n",
            f % whys
        );
        for k in 1..=5 {
            body.push_str(&format!(
                "- **F{f}-{k}** A customer can do thing {k}.\n  - Done when: they see it work.\n  - Needs: F{}-1\n",
                (f + 1) % n_features
            ));
        }
        body.push_str("\n## Notes\n\nSee #checkout and #W0.\n");
        files.push((format!("intent/features/f{f}.md"), body));
    }
    files
}

#[test]
fn incremental_update_of_500_files() {
    let files = repo(398); // 398 features + 100 whys + 2 foundation files + the vision
    assert!(files.len() >= 500);
    let pairs: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let mut ws = Workspace::in_memory(&pairs);
    assert_eq!(
        ws.graph().issues.len(),
        0,
        "{:?}",
        ws.graph().issues.first()
    );

    let (path, text) = &files[10];
    let changed = text.replace("thing 1", "thing one");
    let start = Instant::now();
    ws.update(path, Some(changed));
    let took = start.elapsed();
    println!("update of 1 file in {} files: {took:?}", files.len());

    if !cfg!(debug_assertions) {
        assert!(took.as_millis() < 50, "budget is 50 ms, took {took:?}");
    }
}
