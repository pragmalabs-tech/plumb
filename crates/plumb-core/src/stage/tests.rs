use super::*;
use crate::Workspace;
use crate::model::Code;

const VISION: &str = "# V\n\nWhy.\n\n## Missions\n\n1. **M-ONE** First.\n2. **M-TWO** Second.\n";

fn goal(id: &str, mission: &str) -> String {
    format!("---\nid: {id}\nmetric: m\ntarget: t\nmission: {mission}\n---\n\n# {id}\n")
}

/// `specs` are `(id, extra lines)`; every one has a Done when and a check.
fn feature(id: &str, front: &str, specs: &[(&str, &str)]) -> String {
    let mut t = format!("---\nid: {id}\n{front}\n---\n\n# {id}\n\nOne line.\n\n## Specs\n\n");
    for (s, more) in specs {
        t.push_str(&format!(
            "- **{s}** A thing.\n  - Done when: x.\n  - Checked by: test t\n{more}"
        ));
    }
    t
}

/// Features in files named by ID, two goals on two missions, and a ledger of `(spec, status, day)`.
fn ws(features: &[(&str, String)], rows: &[(&str, &str, &str)]) -> Workspace {
    let ledger: String = rows
        .iter()
        .map(|(id, st, day)| {
            let proof = if *st == "agreed" {
                "review PR #1"
            } else {
                "PR #2"
            };
            format!("| {id} | {st} | {day} | {proof} |\n")
        })
        .collect();
    let mut files = vec![
        ("intent/vision.md".to_owned(), VISION.to_owned()),
        ("intent/goals/one.md".to_owned(), goal("G-ONE", "M-ONE")),
        ("intent/goals/two.md".to_owned(), goal("G-TWO", "M-TWO")),
        (
            "intent/_foundation/status.md".to_owned(),
            format!("# L\n\n| Spec | Status | Since | Evidence |\n|---|---|---|---|\n{ledger}"),
        ),
    ];
    for (id, t) in features {
        files.push((
            format!("intent/features/{}.md", id.to_lowercase()),
            t.clone(),
        ));
    }
    let pairs: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    Workspace::in_memory(&pairs)
}

fn stage_of(w: &Workspace, id: &str) -> (Stage, Vec<String>) {
    let Some(NodeData::Feature(f)) = w.graph().node(id).map(|n| &n.data) else {
        panic!("no feature {id}")
    };
    (
        f.stage,
        f.waits_for
            .iter()
            .map(|x| format!("{}: {}", x.id, x.why))
            .collect(),
    )
}

const ONE: &str = "goals: [G-ONE]";
const DAY: &str = "2026-01-01";

/// STAGES-2: one feature in each stage, and what a feature waits for.
#[test]
fn stage_from_files() {
    let features = [
        ("IDEA", feature("IDEA", ONE, &[])),
        (
            "TALK",
            feature("TALK", ONE, &[("TALK-1", ""), ("TALK-2", "")]),
        ),
        (
            "HELD",
            feature("HELD", "goals: [G-ONE]\nneeds: [TALK]", &[("HELD-1", "")]),
        ),
        (
            "FREE",
            feature("FREE", "goals: [G-ONE]\nneeds: [DONE]", &[("FREE-1", "")]),
        ),
        ("DONE", feature("DONE", ONE, &[("DONE-1", "")])),
    ];
    let rows = [
        ("TALK-1", "agreed", DAY),
        ("HELD-1", "agreed", DAY),
        ("FREE-1", "agreed", DAY),
        ("DONE-1", "agreed", DAY),
        ("DONE-1", "built", DAY),
    ];
    let w = ws(&features, &rows);
    assert_eq!(stage_of(&w, "IDEA"), (Stage::Idea, vec![]));
    assert_eq!(
        stage_of(&w, "TALK"),
        (Stage::Discussion, vec!["TALK-2: not agreed".into()])
    );
    assert_eq!(
        stage_of(&w, "HELD"),
        (Stage::Decided, vec!["TALK: not done".into()])
    );
    assert_eq!(stage_of(&w, "FREE"), (Stage::Ready, vec![]));
    assert_eq!(stage_of(&w, "DONE"), (Stage::Done, vec![]));

    let json = serde_json::to_value(w.graph()).unwrap();
    let held = json["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == "HELD")
        .unwrap();
    assert_eq!(held["stage"], "decided");
    assert_eq!(held["waits_for"][0]["id"], "TALK");

    // A built feature that gains a spec is discussed again.
    let mut features = features;
    features[4].1 = feature("DONE", ONE, &[("DONE-1", ""), ("DONE-2", "")]);
    let w = ws(&features, &rows);
    assert_eq!(stage_of(&w, "DONE").0, Stage::Discussion);
    assert_eq!(stage_of(&w, "FREE").0, Stage::Decided);
}

/// An unbuilt spec in another feature, and an error on one of its own specs, hold it back.
#[test]
fn specs_hold_a_feature_back() {
    let rows = [("A-1", "agreed", DAY), ("B-1", "agreed", DAY)];
    let a = feature("A", ONE, &[("A-1", "  - Needs: B-1\n")]);
    let b = feature("B", ONE, &[("B-1", "  - Follows: RULE-NOPE\n")]);
    let w = ws(&[("A", a), ("B", b)], &rows);
    assert_eq!(
        stage_of(&w, "A"),
        (Stage::Decided, vec!["B-1: not built, needed by A-1".into()])
    );
    assert_eq!(
        stage_of(&w, "B"),
        (Stage::Decided, vec!["B-1: broken-link".into()])
    );
}

/// STAGES-1: needs link both ways, must name a feature, and a circle is one error.
#[test]
fn features_need_features() {
    let f = |id: &str, needs: &str| {
        feature(
            id,
            &format!("goals: [G-ONE, G-TWO]\nneeds: [{needs}]"),
            &[(&format!("{id}-1"), "")],
        )
    };
    let codes = |w: &Workspace| {
        w.graph()
            .issues
            .iter()
            .map(|i| (i.code, i.file.to_string(), i.pos.line))
            .collect::<Vec<_>>()
    };
    let w = ws(
        &[
            ("A", f("A", "B")),
            ("B", feature("B", "goals: [G-ONE, G-TWO]", &[])),
        ],
        &[],
    );
    assert_eq!(codes(&w), vec![]);
    assert!(
        w.graph()
            .edges
            .iter()
            .any(|e| e.kind == EdgeKind::Needs && &*e.from == "A" && &*e.to == "B")
    );

    for nothing in ["NOPE", "G-ONE", "A-1"] {
        let w = ws(&[("A", f("A", nothing))], &[]);
        assert_eq!(
            codes(&w),
            vec![(Code::BrokenLink, "intent/features/a.md".into(), 4)],
            "{nothing}"
        );
    }

    // D needs the circle but isn't in it.
    let w = ws(
        &[
            ("A", f("A", "B")),
            ("B", f("B", "C")),
            ("C", f("C", "A")),
            ("D", f("D", "A")),
        ],
        &[],
    );
    assert_eq!(
        codes(&w),
        vec![(Code::NeedsCircle, "intent/features/a.md".into(), 4)]
    );
    assert!(w.graph().issues[0].message.contains("A → B → C → A"));
    let w = ws(&[("A", f("A", "A"))], &[]);
    assert_eq!(codes(&w).len(), 1);
}

/// STAGES-3: the missions' order, then what unblocks the most, then the oldest agreement.
#[test]
fn next_is_ordered() {
    let two = "goals: [G-TWO]";
    let features = [
        ("LATE", feature("LATE", ONE, &[("LATE-1", "")])),
        ("EARLY", feature("EARLY", ONE, &[("EARLY-1", "")])),
        ("KEY", feature("KEY", ONE, &[("KEY-1", "")])),
        ("OTHER", feature("OTHER", two, &[("OTHER-1", "")])),
        (
            "HELD",
            feature("HELD", "goals: [G-TWO]\nneeds: [KEY]", &[("HELD-1", "")]),
        ),
        ("OPEN", feature("OPEN", two, &[("OPEN-1", "")])),
    ];
    let rows = [
        ("LATE-1", "agreed", "2026-01-03"),
        ("EARLY-1", "agreed", "2026-01-02"),
        ("KEY-1", "agreed", "2026-01-04"),
        ("OTHER-1", "agreed", "2026-01-01"),
        ("HELD-1", "agreed", "2026-01-01"),
    ];
    let w = ws(&features, &rows);
    let text = to_text(&next(w.graph()));
    assert_eq!(
        text,
        "Ready to build, in order\n\
         \x20 1. KEY  KEY\n     mission 1, M-ONE · unblocks 1 feature · agreed 2026-01-04\n\
         \x20 2. EARLY  EARLY\n     mission 1, M-ONE · unblocks nothing · agreed 2026-01-02\n\
         \x20 3. LATE  LATE\n     mission 1, M-ONE · unblocks nothing · agreed 2026-01-03\n\
         \x20 4. OTHER  OTHER\n     mission 2, M-TWO · unblocks nothing · agreed 2026-01-01\n\
         \nWaiting\n\
         \x20 HELD  Decided  HELD\n     KEY: not done\n\
         \x20 OPEN  Discussion  OPEN\n     OPEN-1: not agreed\n"
    );
    assert_eq!(to_text(&next(ws(&features, &rows).graph())), text);
}

/// SHAPE-5: what is discussed isn't built, and neither is what needs it.
#[test]
fn a_talk_holds_what_needs_it() {
    let w = ws(
        &[
            ("BASE", feature("BASE", "goals: [G-ONE]", &[("BASE-1", "")])),
            (
                "NEXT",
                feature("NEXT", "goals: [G-ONE]\nneeds: [BASE]", &[("NEXT-1", "")]),
            ),
            (
                "FAR",
                feature(
                    "FAR",
                    "goals: [G-ONE]",
                    &[
                        ("FAR-1", "  - Clashes: BASE-1\n"),
                        ("FAR-2", "  - Needs: BASE-1\n"),
                    ],
                ),
            ),
            (
                "ALONE",
                feature("ALONE", "goals: [G-ONE]", &[("ALONE-1", "")]),
            ),
        ],
        &[
            ("BASE-1", "built", "2026-01-01"),
            ("NEXT-1", "agreed", "2026-01-01"),
            ("ALONE-1", "agreed", "2026-01-01"),
        ],
    );
    let ids = |all: &[Id]| all.iter().map(|i| i.to_string()).collect::<Vec<_>>();
    let on = depends(w.graph(), "BASE");
    assert_eq!(ids(&on.features), ["FAR", "NEXT"]);
    assert_eq!(ids(&on.specs), ["FAR-1", "FAR-2"]);
    assert_eq!(depends(w.graph(), "ALONE"), Depends::default());

    let mut g = w.graph().clone();
    with_talks(&mut g, &BTreeSet::from(["BASE".to_owned()]));
    let stage = |id: &str| match &g.node(id).unwrap().data {
        NodeData::Feature(f) => (f.stage, f.waits_for.clone()),
        _ => panic!("no feature {id}"),
    };
    let wait = |why: &str| {
        vec![Wait {
            id: "BASE".into(),
            why: why.into(),
        }]
    };
    assert_eq!(stage("BASE"), (Stage::Discussion, wait("being discussed")));
    assert_eq!(stage("ALONE").0, Stage::Ready);
    assert_eq!(stage("NEXT"), (Stage::Decided, wait("not done")));
}
