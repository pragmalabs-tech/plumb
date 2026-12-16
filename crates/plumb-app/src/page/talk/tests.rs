use std::path::{Path, PathBuf};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use plumb_core::Workspace;
use plumb_core::model::{NodeData, Severity, Stage};
use plumb_run::{State, Store, shape};

use crate::agents::open;
use crate::app::{Plumb, View};
use crate::page::tests::{Acts, click, less_than_a_second};
use crate::testing::{LEDGER, app, at, git, repo, settle};

const WISH: &str = "intent/features/wish.md";
const SHOP: &str = "intent/features/shop.md";
const IDEA: &str = "intent/ideas/wish.md";

/// The stand-in for `claude` (intent/features/run.md, Notes). Each time it's asked it keeps what
/// it was told, and plays the next turn that the test wrote, in the Shaper's own copy.
const SHAPER: &str = r#"#!/bin/sh
n=$(( $(cat "$ACTS/count" 2>/dev/null || echo 0) + 1 )); echo $n > "$ACTS/count"
cat > "$ACTS/prompt.$n"
pwd > "$ACTS/cwd.$n"
echo '{"type":"system","subtype":"init","session_id":"s'$n'","tools":["StructuredOutput"]}'
[ ! -f "$ACTS/turn.$n" ] || . "$ACTS/turn.$n"
echo '{"type":"result","is_error":false,"result":"","structured_output":'"$(cat "$ACTS/answer.$n")"'}'
"#;

fn feature(id: &str, front: &str, specs: &[(&str, &str)]) -> String {
    let mut t = format!(
        "---\nid: {id}\ngoals: [G]\n{front}---\n\n# The {id} one\n\nPeople get a {id}.\n\n## Specs\n\n"
    );
    for (i, (text, more)) in specs.iter().enumerate() {
        let i = i + 1;
        t += &format!(
            "- **{id}-{i}** {text}\n  - Done when: someone sees it.\n  - Checked by: test {}_{i}\n{more}",
            id.to_lowercase()
        );
    }
    t
}

fn wish(two: &str) -> String {
    let specs = [
        ("You keep a thing for later.", ""),
        (two, ""),
        ("You can take it off.", ""),
    ];
    feature("WISH", "", &specs)
}

/// Two ideas, and SHOP, which is merged. LATER and NEXT need it and can be built. OTHER isn't agreed,
/// and its specs are linked to SHOP's: one needs SHOP-1, one clashes with SHOP-2, and the third
/// isn't linked. NEXT-1 names SHOP-1 in its sentence.
fn product(name: &str) -> (PathBuf, Store, Acts) {
    let files: [(&str, String); 11] = [
        (
            IDEA,
            "---\nid: IDEA-WISH\ndate: 2026-01-01\n---\n\nA wish list: “for later”.\n".into(),
        ),
        (
            "intent/ideas/gifts.md",
            "---\nid: IDEA-GIFTS\ndate: 2026-01-02\n---\n\nWrap it.\n".into(),
        ),
        (SHOP, feature("SHOP", "", &[("You buy.", ""), ("You pay.", "")])),
        (
            "intent/features/later.md",
            feature("LATER", "needs: [SHOP]\n", &[("It is quick.", "")]),
        ),
        (
            "intent/features/other.md",
            feature(
                "OTHER",
                "",
                &[
                    ("It is calm.", "  - Needs: SHOP-1\n"),
                    ("It shows it.", "  - Clashes: SHOP-2\n"),
                    ("It is small.", ""),
                ],
            ),
        ),
        (
            "intent/features/next.md",
            feature("NEXT", "needs: [SHOP]\n", &[("It follows #SHOP-1 at once.", "")]),
        ),
        (
            "intent/vision.md",
            "# V\n\nWhy.\n\n## Missions\n\n1. **M-ONE** One.\n".into(),
        ),
        (
            "intent/goals/g.md",
            "---\nid: G\nmetric: m\ntarget: t\nmission: M-ONE\n---\n\n# G\n\nA result.\n".into(),
        ),
        // An error that was there before.
        (
            "intent/goals/old.md",
            "---\nid: G-OLD\nmetric: m\ntarget: t\nmission: M-NOWHERE\n---\n\n# Old\n\nA result.\n".into(),
        ),
        (
            LEDGER,
            "# L\n\n| Spec | Status | Since | Evidence |\n|---|---|---|---|\n| SHOP-1 | built | 2026-01-01 | PR #1 |\n| SHOP-2 | built | 2026-01-01 | PR #1 |\n| LATER-1 | agreed | 2026-01-01 | review PR #1 |\n| NEXT-1 | agreed | 2026-01-01 | review PR #1 |\n".into(),
        ),
        ("shop.ts", "buy();\n".into()),
    ];
    let root = repo(&format!("talk-{name}"), &files);
    let store = open(&root).unwrap();
    let acts = Acts::played(&root, SHAPER);
    (root, store, acts)
}

impl Acts {
    /// What it does and answers the Nth time it's asked.
    fn turn(&self, n: usize, writes: &[(&str, &str)], answer: &str) {
        let mut does = String::new();
        for (file, text) in writes {
            let from = self.0.join(format!("{n}-{}", file.replace('/', "-")));
            std::fs::write(&from, text).unwrap();
            let dir = Path::new(file).parent().unwrap().display();
            does += &format!("mkdir -p './{dir}'; cp '{}' '{file}'\n", from.display());
        }
        std::fs::write(self.0.join(format!("turn.{n}")), does).unwrap();
        std::fs::write(self.0.join(format!("answer.{n}")), answer).unwrap();
    }

    fn told(&self, n: usize) -> String {
        std::fs::read_to_string(self.0.join(format!("prompt.{n}"))).unwrap()
    }

    fn asked(&self) -> usize {
        let n = std::fs::read_to_string(self.0.join("count")).unwrap_or_default();
        n.trim().parse().unwrap_or(0)
    }
}

type App = Entity<Plumb>;

fn opened<'a>(
    root: &Path,
    id: &str,
    cx: &'a mut TestAppContext,
) -> (App, &'a mut VisualTestContext) {
    let (app, cx) = app(root, View::Board, cx);
    cx.simulate_resize(size(px(1440.), px(2000.)));
    settle(cx);
    click(cx, &format!("card-{id}"));
    sees(cx, &format!("page-{id}"));
    (app, cx)
}

fn sees(cx: &mut VisualTestContext, what: &str) {
    let b = at(cx, what).unwrap_or_else(|| panic!("no {what:?} on the screen"));
    assert!(b.size.height > px(0.), "{what}");
}

fn no(cx: &mut VisualTestContext, what: &str) {
    assert!(at(cx, what).is_none(), "{what:?} is on the screen");
}

fn types(cx: &mut VisualTestContext, words: &str) {
    click(cx, "words");
    cx.simulate_input(words);
    settle(cx);
}

/// Waits until the Shaper has done what the last click asked for, and the page shows it.
fn its_turn(cx: &mut VisualTestContext, store: &Store, acts: &Acts, id: &str) {
    no(cx, "page-refused");
    let rests = || shape::talk(store, id).is_some_and(|(r, _)| !r.is_going());
    acts.until(rests, "end of the turn");
    let (run, _) = shape::talk(store, id).unwrap();
    assert!(
        matches!(run.state, State::Waiting | State::Asks(_)),
        "{:?}",
        run.state
    );
    for _ in 0..3 {
        less_than_a_second(cx);
    }
}

fn says(cx: &mut VisualTestContext, store: &Store, acts: &Acts, id: &str, words: &str) {
    types(cx, words);
    click(cx, "send");
    its_turn(cx, store, acts, id);
}

fn text(root: &Path, file: &str) -> String {
    std::fs::read_to_string(root.join(file)).unwrap()
}

fn head(root: &Path) -> String {
    git(root, &["rev-parse", "main"])
}

fn errors(root: &Path) -> Vec<String> {
    let ws = Workspace::open(root).unwrap();
    let all = ws.graph().issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| format!("{}: {}", i.file, i.message))
        .collect()
}

fn stage(store: &Store, id: &str) -> Stage {
    let mut g = Workspace::open(&store.repo).unwrap().graph().clone();
    store.overlay(&mut g).unwrap();
    match &g.node(id).unwrap().data {
        NodeData::Feature(f) => f.stage,
        _ => panic!("{id} isn't a feature"),
    }
}

/// SHAPE-1.
#[gpui_kit::test]
fn idea_becomes_specs(cx: &mut TestAppContext) {
    let (root, store, acts) = product("idea");
    let (main, had) = (head(&root), errors(&root));
    assert_eq!(had.len(), 1);
    // What it does outside its one file never reaches the owner's.
    let two = "Friends can see it.";
    let strays = [
        ("shop.ts", "broken(\n"),
        ("intent/goals/g.md", "gone\n"),
        ("new/app.ts", "hi();\n"),
    ];
    let with = |text: &'static str| [&[(WISH, text)][..], &strays[..]].concat();
    // The first try names no goal, one spec has no check, and one no Done when.
    let good: &'static str = wish(two).leak();
    let bad = good
        .replace("goals: [G]\n", "")
        .replace("  - Checked by: test wish_2\n", "")
        .replace(
            "take it off.\n  - Done when: someone sees it.",
            "take it off.",
        );
    let answer = r#"{"feature":"WISH","says":"I wrote three specs.","changes":[]}"#;
    acts.turn(1, &with(bad.leak()), answer);
    // The second has all of that, and brings an error of its own: its goal isn't there.
    let broken = good.replace("goals: [G]", "goals: [NO-GOAL]");
    acts.turn(2, &with(broken.leak()), answer);
    acts.turn(3, &with(good), answer);
    // When it's asked again, what the owner has of the drafts before is written down.
    for n in [2, 3] {
        let turn = acts.0.join(format!("turn.{n}"));
        let does = std::fs::read_to_string(&turn).unwrap();
        let look = format!(
            "git -C '{}' status --porcelain -uall > \"$ACTS/owner.{n}\"\n",
            root.display()
        );
        std::fs::write(&turn, look + &does).unwrap();
    }

    // The idea's page has its words, and a place to talk.
    let (app, cx) = opened(&root, "IDEA-WISH", cx);
    sees(
        cx,
        "says: Your idea, in your words: “A wish list: “for later”.”",
    );
    sees(cx, "send is off");
    says(cx, &store, &acts, "IDEA-WISH", "Friends should see it");

    // The Shaper was told the idea and the message, and what was missing.
    let told = acts.told(1);
    for part in [
        "You are the Shaper",
        "A wish list: “for later”.",
        "Friends should see it",
    ] {
        assert!(told.contains(part), "{part}");
    }
    let told = acts.told(2);
    for part in [
        "names no goal",
        "WISH-2 has no `Checked by:`",
        "WISH-3 has no `Done when:`",
    ] {
        assert!(told.contains(part), "{part} in {told}");
    }
    // A goal, a check and a Done when aren't enough: it was told the new error, and only that one.
    let told = acts.told(3);
    let (_, told) = told.split_once("# What to answer now").unwrap();
    let (_, told) = told.split_once("can't be used yet:").unwrap();
    assert!(told.contains("intent/features/wish.md:3: "), "{told}");
    assert!(told.contains("NO-GOAL"), "{told}");
    for other in ["names no goal", "has no `", "M-NOWHERE"] {
        assert!(!told.contains(other), "{other} in {told}");
    }
    assert_eq!(acts.asked(), 3);
    // The owner got neither of those drafts.
    for n in [2, 3] {
        let had = std::fs::read_to_string(acts.0.join(format!("owner.{n}"))).unwrap();
        assert_eq!(had, "", "before try {n}");
    }

    // One message made a feature with a goal, and a check for each spec.
    let ws = Workspace::open(&root).unwrap();
    let g = ws.graph();
    let NodeData::Feature(f) = &g.node("WISH").unwrap().data else {
        panic!("WISH isn't a feature");
    };
    assert_eq!(f.goals.iter().map(|g| &**g).collect::<Vec<_>>(), ["G"]);
    for id in ["WISH-1", "WISH-2", "WISH-3"] {
        let NodeData::Spec(s) = &g.node(id).unwrap().data else {
            panic!("{id} isn't a spec");
        };
        assert!(s.done_when.is_some() && !s.checks.is_empty(), "{id}");
    }
    assert_eq!(errors(&root), had, "lint has no new errors");
    let NodeData::Idea(i) = &g.node("IDEA-WISH").unwrap().data else {
        panic!("the idea is gone");
    };
    assert_eq!(i.became.as_deref(), Some("WISH"));
    assert_eq!(i.said.trim(), "A wish list: “for later”.");

    // Nothing else is different, also not on `main`.
    let mut now: Vec<String> = git(&root, &["status", "--porcelain", "-uall"])
        .lines()
        .map(|l| l[3..].to_owned())
        .collect();
    now.sort();
    assert_eq!(now, [WISH, IDEA]);
    assert_eq!(head(&root), main);
    let copy = std::fs::read_to_string(acts.0.join("cwd.3")).unwrap();
    assert!(!Path::new(copy.trim()).starts_with(&root));

    // The page is the feature's now, with its specs and what the Shaper said.
    sees(cx, "page-WISH");
    no(cx, "page-IDEA-WISH");
    for says in [
        "reads: WISH-2 Friends can see it.",
        "reads: Checked by: test wish_2",
        "goal-G",
        "says: I wrote three specs.",
        "agree is on",
    ] {
        sees(cx, says);
    }
    assert!(at(cx, "card-WISH").is_some() && at(cx, "card-IDEA-WISH").is_none());

    // And it's where the talk goes on.
    acts.turn(
        4,
        &[],
        r#"{"says":"A friend is who has the link.","changes":[]}"#,
    );
    says(cx, &store, &acts, "WISH", "Who is a friend?");
    let told = acts.told(4);
    for part in [
        "Friends should see it",
        "I wrote three specs.",
        "Who is a friend?",
    ] {
        assert!(told.contains(part), "{part}");
    }
    sees(cx, "says: A friend is who has the link.");
    app.read_with(cx, |app, _| assert!(app.page.refused.is_none()));
}

/// SHAPE-2.
#[gpui_kit::test]
fn questions_have_a_recommendation(cx: &mut TestAppContext) {
    let (root, store, acts) = product("question");
    let ask = |recommended: &str| {
        format!(
            r#"{{"says":"One thing is open.","changes":[],"question":{{"question":"Who sees it?","choices":[{{"label":"Only you","note":"It stays private."}},{{"label":"Who has the link","note":"You send it yourself."}},{{"label":"Everyone","note":"It is public."}}]{recommended},"why":"People share it for a birthday."}}}}"#
        )
    };
    let two = r#","recommended":2"#;
    // Without a recommendation the owner doesn't get to see it.
    acts.turn(1, &[(WISH, &wish("You see it."))], &ask(""));
    for n in 2..=4 {
        acts.turn(n, &[(WISH, &wish("You see it."))], &ask(two));
    }
    acts.turn(5, &[], r#"{"says":"Then it's decided.","changes":[]}"#);
    let (_, cx) = opened(&root, "IDEA-WISH", cx);
    says(cx, &store, &acts, "IDEA-WISH", "Go");
    let told = acts.told(1);
    for rule in [
        "Ask only about what or why",
        "Never ask how to build it",
        "Ask one question",
        "say which you recommend and why",
    ] {
        assert!(told.contains(rule), "{rule}");
    }
    assert!(acts.told(2).contains("`recommended` is the number"));

    // The question, its choices with what each means, and the recommended one is marked.
    let shows = |cx: &mut VisualTestContext| {
        for says in [
            "asks: Who sees it?",
            "says: One thing is open.",
            "choice-1 is off",
            "choice-2 is on",
            "choice-3 is off",
            "choice-2: Recommended",
            "recommends: Who has the link. People share it for a birthday.",
            "own-answer is off",
            "decide is on",
        ] {
            sees(cx, says);
        }
        for other in ["choice-1: Recommended", "choice-3: Recommended"] {
            no(cx, other);
        }
        // One thing at a time: nothing else can be said or agreed beside it.
        no(cx, "send");
        no(cx, "agree");
    };
    shows(cx);
    let answered = |n: usize, with: &str| {
        let told = acts.told(n);
        let said = format!("You asked: Who sees it?\n\nThe owner answered: {with}\n");
        assert!(told.contains(&said), "{with} in {told}");
    };

    // The recommended one is there to take.
    click(cx, "decide");
    its_turn(cx, &store, &acts, "WISH");
    answered(3, "Who has the link");

    // One click picks another.
    shows(cx);
    click(cx, "choice-3");
    for says in ["choice-3 is on", "choice-2 is off"] {
        sees(cx, says);
    }
    click(cx, "decide");
    its_turn(cx, &store, &acts, "WISH");
    answered(4, "Everyone");

    // Or the owner's own words.
    shows(cx);
    click(cx, "own-answer");
    for says in ["own-answer is on", "choice-2 is off", "decide is off"] {
        sees(cx, says);
    }
    click(cx, "choice-1");
    // Typing is enough.
    types(cx, "My family, and  nobody else");
    sees(cx, "own-answer is on");
    click(cx, "decide");
    its_turn(cx, &store, &acts, "WISH");
    answered(5, "My family, and  nobody else");
    no(cx, "asks: Who sees it?");
    sees(cx, "agree is on");
}

/// SHAPE-3.
#[gpui_kit::test]
fn changes_since_you_looked(cx: &mut TestAppContext) {
    let (root, store, acts) = product("changes");
    let (first, then) = ("You can have ten.", "You can have as many as you like.");
    let why = "You said people keep whole seasons.";
    acts.turn(
        1,
        &[(WISH, &wish(first))],
        r#"{"says":"Written.","changes":[]}"#,
    );
    // A change without its reason is sent back.
    let silent = r#"{"says":"Changed.","changes":[]}"#;
    acts.turn(2, &[(WISH, &wish(then))], silent);
    let because = |spec: &str, why: &str| {
        format!(r#"{{"says":"Changed.","changes":[{{"spec":"{spec}","why":"{why}"}}]}}"#)
    };
    acts.turn(3, &[], &because("WISH-2", why));
    let third = wish(then).replace("take it off.", "take it off with one press.");
    let third = third.replace(
        "press.\n  - Done when: someone sees it.",
        "press.\n  - Done when: it is gone at once.",
    );
    acts.turn(
        4,
        &[(WISH, &third)],
        &because("WISH-3", "You said it's slow."),
    );

    let (_, cx) = opened(&root, "IDEA-WISH", cx);
    says(cx, &store, &acts, "IDEA-WISH", "Go");
    // All of it is new, so nothing is marked as changed.
    sees(cx, "reads: WISH-2 You can have ten.");
    no(cx, "changed");

    says(cx, &store, &acts, "WISH", "Ten is too few");
    assert!(
        acts.told(3)
            .contains("WISH-2 changed, and `changes` doesn't say why")
    );
    let only = |cx: &mut VisualTestContext, spec: &str| {
        for id in ["WISH-1", "WISH-2", "WISH-3"] {
            let is = at(cx, &format!("changed-{id}")).is_some();
            assert_eq!(is, id == spec, "{id}");
        }
    };
    only(cx, "WISH-2");
    for shown in [
        format!("Before: {first}"),
        format!("Now: {then}"),
        format!("says: {why}"),
    ] {
        sees(cx, &shown);
    }

    // It stays until the owner has looked, and then it isn't shown again.
    less_than_a_second(cx);
    only(cx, "WISH-2");
    click(cx, "card-OTHER");
    less_than_a_second(cx);
    click(cx, "card-WISH");
    less_than_a_second(cx);
    sees(cx, "page-WISH");
    no(cx, "changed");

    // The next one is beside what they saw last, also what it says about when it's done.
    says(cx, &store, &acts, "WISH", "Faster");
    only(cx, "WISH-3");
    for shown in [
        "Before: You can take it off.",
        "Now: You can take it off with one press.",
        "Before: Done when: someone sees it.",
        "Now: Done when: it is gone at once.",
        "says: You said it's slow.",
    ] {
        sees(cx, shown);
    }
}

/// SHAPE-4.
#[gpui_kit::test]
fn agree_and_drop(cx: &mut TestAppContext) {
    let (root, store, acts) = product("agree");
    let written = r#"{"says":"Written.","changes":[]}"#;
    let good = wish("Friends see it.");
    acts.turn(1, &[(WISH, &good)], written);
    let gifts = feature("GIFTS", "", &[("It is wrapped.", "")]);
    acts.turn(2, &[("intent/features/gifts.md", &gifts)], written);
    let main = head(&root);
    let (app, cx) = opened(&root, "IDEA-WISH", cx);
    says(cx, &store, &acts, "IDEA-WISH", "Go");

    // With an error in it, Agree can't be pressed, and the page says what it is.
    let write = |cx: &mut VisualTestContext, text: &str| {
        std::fs::write(root.join(WISH), text).unwrap();
        let p = app.read_with(cx, |app, _| app.project.clone()).unwrap();
        p.update(cx, |p, cx| p.reread(WISH, cx));
        less_than_a_second(cx);
        less_than_a_second(cx);
    };
    write(cx, &good.replace("goals: [G]", "goals: [NO-GOAL]"));
    let wrong = shape::agreeing(&store, "WISH").unwrap().errors;
    assert_eq!(wrong.len(), 1, "{wrong:?}");
    sees(cx, &format!("error: {}", wrong[0]));
    sees(cx, "agree is off");
    click(cx, "agree");
    assert!(shape::agree(&store, "WISH").is_err());
    assert_eq!(head(&root), main);
    assert!(!text(&root, LEDGER).contains("WISH"));

    // Put right, one press agrees it. What was wrong elsewhere doesn't stand in its way.
    write(cx, &good);
    no(cx, &format!("error: {}", wrong[0]));
    sees(cx, "agree is on");
    click(cx, "agree");
    no(cx, "page-refused");
    let log = git(&root, &["log", "main", "--reverse", "--format=%h %s", "-2"]);
    let (first, second) = log.trim().split_once('\n').unwrap();
    let (sha, subject) = first.split_once(' ').unwrap();
    assert_eq!(subject, "Agree WISH: The WISH one");
    assert!(second.ends_with("Record WISH-1, WISH-2, WISH-3 as agreed"));
    let on_main = |file: &str| git(&root, &["show", &format!("main:{file}")]);
    assert_eq!(on_main(WISH), good);
    assert!(on_main(IDEA).contains("became: WISH"));
    let ledger = on_main(LEDGER);
    for id in ["WISH-1", "WISH-2", "WISH-3"] {
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with(&format!("| {id} ")))
            .collect();
        assert_eq!(rows.len(), 1, "{ledger}");
        assert!(rows[0].contains("| agreed |") && rows[0].contains(&format!("commit {sha}")));
    }
    assert_eq!(git(&root, &["status", "--porcelain"]), "");
    assert_eq!(git(&root, &["rev-list", "--count", "main"]).trim(), "3");
    less_than_a_second(cx);
    assert_eq!(stage(&store, "WISH"), Stage::Ready);
    no(cx, "agree");

    // Drop, after a draft was made: nothing without a reason, and the idea stays with it.
    click(cx, "card-IDEA-GIFTS");
    less_than_a_second(cx);
    says(cx, &store, &acts, "IDEA-GIFTS", "Go");
    sees(cx, "page-GIFTS");
    click(cx, "drop");
    sees(cx, "drop-it is off");
    click(cx, "drop-it");
    assert!(root.join("intent/features/gifts.md").is_file());
    let reason = "Too much work: \"nobody\" asked # for it";
    types(cx, reason);
    click(cx, "drop-it");
    assert!(!root.join("intent/features/gifts.md").exists());
    let ws = Workspace::open(&root).unwrap();
    let NodeData::Idea(i) = &ws.graph().node("IDEA-GIFTS").unwrap().data else {
        panic!("the idea is gone");
    };
    assert_eq!(i.dropped.as_deref(), Some(reason));
    assert_eq!((i.said.trim(), &i.became), ("Wrap it.", &None));
    assert_eq!(git(&root, &["status", "--porcelain"]), "");
    let last = git(&root, &["log", "-1", "--format=%s", "--name-only"]);
    assert_eq!(last.trim(), "Drop IDEA-GIFTS\n\nintent/ideas/gifts.md");
    no(cx, "page-GIFTS");
    less_than_a_second(cx);
    no(cx, "card-GIFTS");
    no(cx, "card-IDEA-GIFTS");
}

/// SHAPE-5.
#[gpui_kit::test]
fn reopening_shows_what_depends(cx: &mut TestAppContext) {
    let (root, store, acts) = product("reopen");
    let was = text(&root, SHOP);
    let new = was.replace("You pay.", "You pay in parts.");
    let because =
        r#"{"says":"Changed.","changes":[{"spec":"SHOP-2","why":"You said it's a lot at once."}]}"#;
    acts.turn(1, &[(SHOP, &new)], because);
    acts.turn(2, &[(SHOP, &new)], because);
    let (main, ledger) = (head(&root), text(&root, LEDGER));
    assert_eq!(stage(&store, "SHOP"), Stage::Done);
    assert_eq!(stage(&store, "LATER"), Stage::Ready);
    assert_eq!(stage(&store, "NEXT"), Stage::Ready);
    let (app, cx) = opened(&root, "SHOP", cx);

    // Before anything happens, what depends on it: every feature that needs it, also OTHER, where
    // only a spec does, and every spec that is linked to one of its specs, whichever way.
    let lines = [
        "says: What is merged stays as it is until you accept the new version.",
        "says: These features need it: LATER, NEXT, OTHER. The ones not started yet will wait.",
        "says: These specs are linked to its specs: NEXT-1, OTHER-1, OTHER-2.",
    ];
    no(cx, "if-you-change");
    types(cx, "Pay in parts");
    click(cx, "send");
    sees(cx, "if-you-change");
    for l in lines {
        sees(cx, l);
    }
    assert!(shape::talk(&store, "SHOP").is_none() && acts.asked() == 0);
    click(cx, "leave");
    no(cx, "if-you-change");
    assert!(shape::talk(&store, "SHOP").is_none() && acts.asked() == 0);

    // Then it's opened, with the words. Nothing that is merged has changed.
    let same = || {
        assert_eq!(head(&root), main);
        assert_eq!(text(&root, LEDGER), ledger);
        assert_eq!(text(&root, "shop.ts"), "buy();\n");
        assert_eq!(git(&root, &["show", &format!("main:{SHOP}")]), was);
    };
    types(cx, "Pay in parts");
    click(cx, "send");
    click(cx, "reopen");
    its_turn(cx, &store, &acts, "SHOP");
    assert!(acts.told(1).contains("The owner says: Pay in parts"));
    sees(cx, "changed-SHOP-2");
    no(cx, "changed-SHOP-1");
    same();
    assert_eq!(stage(&store, "SHOP"), Stage::Discussion);
    assert_eq!(stage(&store, "LATER"), Stage::Decided, "it waits");
    assert_eq!(stage(&store, "NEXT"), Stage::Decided, "it waits");

    // The owner can still leave it as it was.
    click(cx, "leave");
    no(cx, "page-refused");
    same();
    assert_eq!(text(&root, SHOP), was);
    assert_eq!(stage(&store, "SHOP"), Stage::Done);
    assert_eq!(stage(&store, "LATER"), Stage::Ready);
    assert_eq!(stage(&store, "NEXT"), Stage::Ready);

    // Or agree the new version. The one that changed is to be built again, what is merged is
    // still there, and the other spec stays built.
    less_than_a_second(cx);
    types(cx, "Pay in parts");
    click(cx, "send");
    click(cx, "reopen");
    its_turn(cx, &store, &acts, "SHOP");
    sees(cx, "agree is on");
    click(cx, "agree");
    no(cx, "page-refused");
    let now = text(&root, LEDGER);
    let rows: Vec<&str> = now.strip_prefix(&ledger).unwrap().lines().collect();
    assert!(
        matches!(rows.as_slice(), [one] if one.starts_with("| SHOP-2 | agreed |")),
        "{rows:?}"
    );
    assert_eq!(text(&root, "shop.ts"), "buy();\n");
    let changed = git(&root, &["diff", "--name-only", main.trim(), "main"]);
    assert_eq!(changed.trim(), format!("{LEDGER}\n{SHOP}"));
    assert_eq!(stage(&store, "SHOP"), Stage::Ready);
    assert_eq!(stage(&store, "LATER"), Stage::Decided);
    assert_eq!(stage(&store, "NEXT"), Stage::Decided);
    app.read_with(cx, |app, _| assert!(app.page.refused.is_none()));
}
