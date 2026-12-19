use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use plumb_run::check::{Checked, Outcome, Proof};
use plumb_run::store::now;
use plumb_run::{Hold, Phase, Question, Run, State, Store, git as repo_git};

use crate::agents::open;
use crate::app::{Mode, Plumb, View};
use crate::testing::{LEDGER, app, at, git, repo, run, settle};

const CART: &str = "intent/features/cart.md";

/// CART needs BASE and unlocks LATER. Its branch has one change, in a copy of its own as a run
/// makes it, and the program that a worker would run only writes down how it was started.
pub(crate) fn cart(name: &str) -> (PathBuf, Store, Run) {
    let feature = |id: &str, needs: &str, specs: &str| {
        let text = format!(
            "---\nid: {id}\ngoals: [G]\nneeds: [{needs}]\n---\n\n# The {id} one\n\nNobody loses a {id}.\n\n## Specs\n\n{specs}"
        );
        (format!("intent/features/{}.md", id.to_lowercase()), text)
    };
    let one = |id: &str| {
        format!("- **{id}-1** It works.\n  - Done when: it does.\n  - Checked by: test a\n")
    };
    let specs = "- **CART-1** A cart is kept.\n  - Done when: it's there the next day.\n  - Checked by: test cart_is_kept\n- **CART-2** It looks calm.\n  - Done when: nothing moves.\n  - Checked by: hand: Owner\n";
    let rows = ["BASE-1 | built", "CART-1 | agreed", "CART-2 | agreed"];
    let rows: String = rows
        .map(|r| format!("| {r} | 2026-01-01 | PR #1 |\n"))
        .concat();
    let files = [
        feature("BASE", "", &one("BASE")),
        feature("CART", "BASE", specs),
        feature("LATER", "CART", "- **LATER-1** It is quick.\n"),
        (
            "intent/vision.md".into(),
            "# V\n\nWhy.\n\n## Missions\n\n1. **M-ONE** One.\n".into(),
        ),
        (
            "intent/goals/g.md".into(),
            "---\nid: G\nmetric: m\ntarget: t\nmission: M-ONE\n---\n\n# G\n\nA result.\n".into(),
        ),
        (
            LEDGER.into(),
            format!("# L\n\n| Spec | Status | Since | Evidence |\n|---|---|---|---|\n{rows}"),
        ),
    ];
    let root = repo(&format!("page-{name}"), &files);
    let store = open(&root).unwrap();
    let mut r = run("CART", Phase::Build, State::Working);
    r.title = "The CART one".into();
    r.base = repo_git::sha(&root, "main").unwrap();
    drop(store.lock().unwrap());
    let copy = store.copy("CART");
    repo_git::copy(&root, "main", &copy).unwrap();
    git(&copy, &["checkout", "-q", "-b", &r.branch()]);
    std::fs::write(copy.join("cart.ts"), "keep();\n").unwrap();
    git(&copy, &["add", "-A"]);
    git(&copy, &["commit", "-q", "-m", "Keep the cart"]);
    r.checked = repo_git::sha(&copy, "HEAD").unwrap();
    repo_git::publish(&root, &copy, &r.branch()).unwrap();
    store.save(&r).unwrap();

    let program = worker(&root);
    std::fs::write(&program, "#!/bin/sh\necho \"$@\" >> \"$0.log\"\n").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    (root, store, r)
}

pub(crate) fn worker(root: &Path) -> PathBuf {
    root.with_extension("worker")
}

/// How each worker was started, once there are this many.
pub(crate) fn workers(root: &Path, n: usize) -> Vec<String> {
    let log = root.with_extension("worker.log");
    for _ in 0..500 {
        let all = std::fs::read_to_string(&log).unwrap_or_default();
        if all.lines().count() >= n {
            return all.lines().map(str::to_owned).collect();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("no worker {n}");
}

fn result(
    spec: &str,
    check: &str,
    outcome: Outcome,
    shows: &str,
    why: Option<(bool, &str)>,
) -> Checked {
    Checked {
        spec: spec.into(),
        proofs: vec![Proof {
            check: check.into(),
            outcome,
            shows: shows.into(),
            picture: None,
        }],
        judged: why.map(|(ok, why)| (ok, why.to_owned())),
    }
}

/// CART as it is when everything was checked: one passed, and one is for a person.
pub(crate) fn proven(r: &mut Run) {
    r.phase = Phase::Accept;
    r.state = State::Waiting;
    r.tries = vec![vec![
        result(
            "CART-1",
            "test cart_is_kept",
            Outcome::Passed,
            "test cart_is_kept ... ok",
            Some((true, "It fails without the change.")),
        ),
        result("CART-2", "hand: Owner", Outcome::Person, "", None),
    ]];
    let picture = concat!(env!("CARGO_MANIFEST_DIR"), "/shots/sign-up.png");
    r.tries[0][0].proofs.push(Proof {
        check: "shot cart".into(),
        outcome: Outcome::Passed,
        shows: picture.into(),
        picture: Some(picture.into()),
    });
}

type App = Entity<Plumb>;

fn opened<'a>(root: &Path, cx: &'a mut TestAppContext) -> (App, &'a mut VisualTestContext) {
    let (app, cx) = app(root, View::Board, cx);
    // Tall enough for the whole page.
    cx.simulate_resize(size(px(1440.), px(2000.)));
    settle(cx);
    click(cx, "card-CART");
    (app, cx)
}

pub(crate) fn click(cx: &mut VisualTestContext, what: &str) {
    let b = at(cx, what).unwrap_or_else(|| panic!("no {what} on the screen"));
    cx.simulate_click(b.center(), Modifiers::default());
    settle(cx);
}

fn sees(cx: &mut VisualTestContext, what: &str) {
    let page = at(cx, "page-CART").expect("the page is open");
    let b = at(cx, what).unwrap_or_else(|| panic!("no {what} on the screen"));
    assert!(
        page.contains(&b.center()) && b.size.height > px(0.),
        "{what}"
    );
}

pub(crate) fn less_than_a_second(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_millis(900));
    settle(cx);
}

/// What a run and its repo are now, without what differs between two repos.
fn left(root: &Path, store: &Store) -> (Run, String, String, String, String) {
    let mut r = store.load("CART.1").unwrap();
    let main = repo_git::sha(root, "main").unwrap();
    // The base is main as it is now, or as it was.
    r.base = if r.base == main {
        "main".into()
    } else {
        "before".into()
    };
    (r.started, r.heard, r.checked) = (0, 0, String::new());
    if let State::Merged { commit } = &mut r.state {
        assert!(git(root, &["log", "--format=%h"]).contains(&**commit));
        commit.clear();
    }
    let ledger = std::fs::read_to_string(root.join(LEDGER)).unwrap();
    let commits = git(
        root,
        &["log", "main", "--topo-order", "--stat", "--format=%B"],
    );
    (
        r,
        std::fs::read_to_string(root.join(CART)).unwrap(),
        // The commit it names is another in each repo.
        ledger
            .lines()
            .map(|l| l.split("commit").next().unwrap_or(""))
            .collect(),
        commits,
        git(root, &["branch", "--format=%(refname:short)"]) + &git(root, &["status", "--short"]),
    )
}

/// PAGE-1. How it looks is checked by a picture.
#[gpui_kit::test]
fn a_page_opens_from_a_card_a_node_and_quick_open(cx: &mut TestAppContext) {
    let (root, store, _) = cart("opens");
    std::fs::remove_dir_all(store.dir(&store.load("CART.1").unwrap())).unwrap();
    let (app, cx) = opened(&root, cx);
    for says in [
        // Why, then the goal, then each spec with how it's done and checked.
        "reads: Nobody loses a CART.",
        "goal-G",
        "reads: CART-1 A cart is kept.",
        "reads: Done when: it's there the next day.",
        "reads: Checked by: test cart_is_kept",
        "reads: CART-2 It looks calm.",
        "reads: Checked by: hand: Owner",
        "needs-BASE: Done",
        "unlocks-LATER: Discussion",
        "master: Allowed to run. Everything it needs is done.",
    ] {
        sees(cx, says);
    }
    // The board stays beside it.
    assert!(at(cx, "card-LATER").is_some());
    // What it unlocks opens its own page, and Esc closes it.
    click(cx, "unlocks-LATER");
    assert!(at(cx, "page-LATER").is_some() && at(cx, "page-CART").is_none());
    // A spec that doesn't say when it's done or how that's checked says so.
    for says in [
        "Done when: nobody has said yet.",
        "Checked by: nobody has said yet.",
    ] {
        assert!(at(cx, &format!("reads: {says}")).is_some(), "{says}");
    }
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(at(cx, "page-LATER").is_none());

    // From Project, with the mouse and with the keys. The node stays in view beside it.
    app.update(cx, |app, cx| app.set_view(View::Project, cx));
    settle(cx);
    click(cx, "node-CART");
    let page = at(cx, "page-CART").unwrap();
    let node = at(cx, "node-CART").unwrap();
    assert!(node.right() < page.left() && node.left() >= px(0.));
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(at(cx, "page-CART").is_none());
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert!(at(cx, "page-CART").is_some());

    // Source is one click away, at the feature.
    click(cx, "panel-source");
    app.read_with(cx, |app, _| {
        let tab = app.tabs.get(app.active).unwrap();
        assert_eq!(app.view, View::Read);
        assert_eq!((tab.path.as_str(), tab.mode), (CART, Mode::Source));
    });

    // ⌘P from there opens the page too.
    app.update(cx, |app, cx| {
        app.close_page(cx);
        app.set_view(View::Read, cx);
    });
    cx.update(|w, cx| {
        let focus = app.read(cx).focus.clone();
        w.focus(&focus, cx);
    });
    settle(cx);
    cx.dispatch_action(crate::app::QuickOpenFile);
    settle(cx);
    cx.simulate_input("CART");
    settle(cx);
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert!(at(cx, "page-CART").is_some());
}

/// PAGE-2.
#[gpui_kit::test]
fn page_follows_the_run(cx: &mut TestAppContext) {
    let (root, store, mut r) = cart("follows");
    let (twin_root, twin, mut other) = cart("follows-twin");
    for r in [&mut r, &mut other] {
        r.since = Some(now() - 10 * 60);
    }
    store.step(&mut r, "Read cart.md".into()).unwrap();
    twin.step(&mut other, "Read cart.md".into()).unwrap();
    let (_, cx) = opened(&root, cx);
    sees(cx, "Now: Read cart.md");
    sees(cx, "Next: Hand over to the Validator");
    // With the two minutes it had worked before.
    sees(cx, "time: 12 min of the 2 h 00 min limit");

    // Each step shows by itself within a second, with the ones before it.
    let mut before: Vec<String> = vec!["Read cart.md".into()];
    for step in ["Edit cart.ts", "Bash npm test", "Edit cart.test.ts"] {
        store.step(&mut r, step.into()).unwrap();
        less_than_a_second(cx);
        sees(cx, &format!("Now: {step}"));
        for b in &before {
            sees(cx, &format!("Done: {b}"));
        }
        before.push(step.into());
    }
    // So does the time.
    r.since = Some(now() - 20 * 60);
    store.save(&r).unwrap();
    less_than_a_second(cx);
    sees(cx, "time: 22 min of the 2 h 00 min limit");
    // A long list keeps the newest, and the rest is one click away.
    for i in 0..9 {
        store.step(&mut r, format!("Read {i}.ts")).unwrap();
    }
    less_than_a_second(cx);
    sees(cx, "Done: Read 7.ts");
    assert!(at(cx, "Done: Read cart.md").is_none());
    let more = at(cx, "Done: Read 2.ts").unwrap();
    let up = gpui_kit::point(more.left(), more.top() - px(18.));
    let head = at(cx, "page-CART").unwrap().left() + px(20.);
    cx.simulate_click(gpui_kit::point(head, up.y), Modifiers::default());
    settle(cx);
    sees(cx, "Done: Read cart.md");

    // The checks are steps too, and they start a new list.
    r.phase = Phase::Check;
    store.step(&mut r, "test cart_is_kept".into()).unwrap();
    less_than_a_second(cx);
    sees(cx, "Now: test cart_is_kept");
    assert!(at(cx, "Done: Read cart.md").is_none());

    // Stop leaves what `plumb stop` leaves.
    r.phase = Phase::Build;
    for (store, r) in [(&store, &mut r), (&twin, &mut other)] {
        (r.step, r.since, r.heard) = ("Edit cart.ts".into(), Some(now() - 60), now());
        store.save(r).unwrap();
    }
    less_than_a_second(cx);
    click(cx, "stop");
    plumb_run::stop(&twin, Some("CART")).unwrap();
    let (stopped, by_command) = (left(&root, &store), left(&twin_root, &twin));
    assert_eq!(stopped.0.state, State::Stopped);
    assert!(stopped.0.worked.abs_diff(by_command.0.worked) <= 2);
    let with_time = |mut l: (Run, String, String, String, String)| {
        l.0.worked = 0;
        l
    };
    assert_eq!(with_time(stopped), with_time(by_command));
    assert!(at(cx, "stop").is_none());
    sees(cx, "go-on is on");

    // The same with a real worker, which runs a stand-in for `claude`. Go on starts the app's own,
    // and the command's way starts its twin.
    let (acts, twin_acts) = (Acts::new(&root), Acts::new(&twin_root));
    click(cx, "go-on");
    let mut by_hand = plumb_run::start(&twin, Some("CART"), &worker(&twin_root))
        .unwrap()
        .worker;
    std::thread::spawn(move || by_hand.wait());
    assert!(at(cx, "page-refused").is_none());
    let pids = [acts.pids(&store), twin_acts.pids(&twin)];
    for (pid, what) in pids.iter().flatten() {
        assert!(is_alive(pid), "{what} doesn't run");
    }

    // Each step it takes is on the page within a second, with the ones before it.
    let steps = ["Read cart.ts", "Edit cart.ts", "Bash npm test"];
    for (i, step) in steps.iter().enumerate() {
        assert!(at(cx, &format!("Now: {step}")).is_none());
        acts.take(i);
        // The page's clock goes as fast as the worker's.
        let (began, mut told) = (Instant::now(), Duration::ZERO);
        while at(cx, &format!("Now: {step}")).is_none() {
            std::thread::sleep(Duration::from_millis(20));
            let real = began.elapsed();
            assert!(real < Duration::from_secs(1), "{step} took too long");
            cx.executor().advance_clock(real - told);
            told = real;
            settle(cx);
        }
        for before in &steps[..i] {
            sees(cx, &format!("Done: {before}"));
        }
        twin_acts.take(i);
        twin_acts.until(|| twin.load("CART.1").unwrap().step == *step, step);
    }

    // Stop ends the worker, `claude` and all it started, and leaves what `plumb stop` leaves.
    click(cx, "stop");
    for (pid, what) in &pids[0] {
        assert!(!is_alive(pid), "{what} still runs after Stop");
    }
    plumb_run::stop(&twin, Some("CART")).unwrap();
    for (pid, what) in &pids[1] {
        assert!(!is_alive(pid), "{what} still runs after `plumb stop`");
    }
    let (stopped, by_command) = (left(&root, &store), left(&twin_root, &twin));
    assert_eq!(stopped.0.state, State::Stopped);
    assert_eq!(with_time(stopped), with_time(by_command));
    assert_eq!(store.steps(&store.load("CART.1").unwrap()), steps);
    assert!(at(cx, "stop").is_none());
    sees(cx, "go-on is on");
}

/// What the stand-in for `claude` does (intent/features/run.md, Notes): it plays a session, one
/// step each time the test lets it. It has a child it waits for, and one whose parent has ended.
const CLAUDE: &str = r#"#!/bin/sh
[ ! -f "$ACTS/over" ] || exit 1
cat > /dev/null
echo '{"type":"system","subtype":"init","session_id":"s","tools":["StructuredOutput"]}'
(sleep 300 & echo $! > "$ACTS/orphan"; sleep 2)
sleep 300 & echo $! > "$ACTS/child"
echo $$ > "$ACTS/claude"
does() {
  while [ ! -f "$ACTS/take.$1" ]; do [ ! -f "$ACTS/over" ] || exit 1; sleep 0.02; done
  echo '{"type":"assistant","message":{"content":[{"type":"tool_use","name":"'"$2"'","input":{'"$3"'}}]}}'
}
does 0 Read '"file_path":"cart.ts"'
does 1 Edit '"file_path":"cart.ts"'
does 2 Bash '"command":"npm test"'
wait
"#;

/// The folder that a worker's `claude` is played from.
pub(crate) struct Acts(pub PathBuf);

/// A test that fails halfway leaves no worker behind: the stand-in ends, each time it's asked. It
/// stays there itself, or the worker would find the person's own `claude`.
impl Drop for Acts {
    fn drop(&mut self) {
        let _ = std::fs::write(self.0.join("over"), "");
    }
}

impl Acts {
    /// From now on the repo's worker is this app's own `run-worker`, with the stand-in on its
    /// PATH and no other `claude`.
    fn new(root: &Path) -> Acts {
        Acts::played(root, CLAUDE)
    }

    /// The same with another stand-in.
    pub(crate) fn played(root: &Path, claude: &str) -> Acts {
        let acts = root.with_extension("acts");
        std::fs::create_dir_all(&acts).unwrap();
        let me = std::env::current_exe().unwrap();
        // The test's program starts `the_worker` below, with what a worker is given before it.
        let start = format!(
            "#!/bin/sh\nexport ACTS='{0}' PATH='{0}/bin:/usr/bin:/bin' PLUMB_STATE_DIR='{1}'\nexec '{2}' \"$@\" page::tests::the_worker --exact --ignored --nocapture\n",
            acts.display(),
            root.with_extension("state").display(),
            me.display(),
        );
        std::fs::create_dir_all(acts.join("bin")).unwrap();
        for (file, text) in [(worker(root), &*start), (acts.join("bin/claude"), claude)] {
            std::fs::write(&file, text).unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        Acts(acts)
    }

    pub(crate) fn until(&self, f: impl Fn() -> bool, what: &str) {
        let began = Instant::now();
        while !f() {
            assert!(began.elapsed() < Duration::from_secs(20), "no {what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The worker and everything it has started, once it's all there.
    fn pids(&self, store: &Store) -> Vec<(String, &'static str)> {
        let dir = store.dir(&store.load("CART.1").unwrap());
        let all = [
            (dir.join("worker"), "the worker"),
            (self.0.join("claude"), "claude"),
            (self.0.join("child"), "its child"),
            (self.0.join("orphan"), "what it left behind"),
        ];
        all.map(|(file, what)| {
            let pid = || {
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                let whole = text.ends_with('\n');
                whole.then(|| text.split_whitespace().next().unwrap_or("").to_owned())
            };
            self.until(|| pid().is_some(), what);
            (pid().unwrap(), what)
        })
        .into()
    }

    /// Lets it take its next step.
    fn take(&self, step: usize) {
        std::fs::write(self.0.join(format!("take.{step}")), "").unwrap();
    }
}

fn is_alive(pid: &str) -> bool {
    let mut ps = std::process::Command::new("ps");
    let out = ps.args(["-o", "stat=", "-p", pid]).output().unwrap();
    let stat = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    !stat.is_empty() && !stat.starts_with('Z')
}

/// DESK-6: an agent's session goes on in the terminal, in its own copy, once nobody works in it.
#[gpui_kit::test]
fn session_opens_in_the_terminal(cx: &mut TestAppContext) {
    let (root, store, mut r) = cart("session");
    r.session = Some("one".into());
    r.since = Some(now());
    store.save(&r).unwrap();
    let (app, cx) = opened(&root, cx);
    assert!(at(cx, "open-session").is_none(), "the Builder is in it");
    (r.state, r.since) = (asks("Yes."), None);
    store.save(&r).unwrap();
    less_than_a_second(cx);
    // Not pressed here: it would start the person's own shell and `claude`.
    sees(cx, "open-session is on");
    let shows = app.read_with(cx, |app, _| app.dock_shows());
    assert!(!shows, "no terminal before it's asked for");
    assert_eq!(
        super::session_line(&store.copy("CART"), "it's"),
        format!(
            "cd '{}' && claude --resume 'it'\\''s'\r",
            store.copy("CART").display()
        )
    );
}

/// Not a test: `plumb-app run-worker RUN REPO`, for the workers that [`Acts`] starts.
#[test]
#[ignore = "a worker of the tests that run one"]
fn the_worker() {
    if let Some(done) = crate::worker() {
        done.unwrap();
    }
}

fn asks(suggestion: &str) -> State {
    State::Asks(Question {
        spec: "CART-2".into(),
        question: "How long is it kept?".into(),
        suggestion: suggestion.into(),
    })
}

/// PAGE-3.
#[gpui_kit::test]
fn answer_from_the_page(cx: &mut TestAppContext) {
    const SUGGESTS: &str = "Thirty days. Nobody comes back later.";
    let (root, store, mut r) = cart("answer");
    let (twin_root, twin, mut other) = cart("answer-twin");
    r.state = asks(SUGGESTS);
    other.state = asks(SUGGESTS);
    store.save(&r).unwrap();
    twin.save(&other).unwrap();
    let (app, cx) = opened(&root, cx);
    sees(cx, "asks: How long is it kept?");
    sees(cx, &format!("suggests: {SUGGESTS}"));

    // One button takes the suggestion.
    sees(cx, "take-suggestion is on");
    click(cx, "answer");
    plumb_run::answer(&twin, "CART", SUGGESTS, &worker(&twin_root)).unwrap();
    let same = |cx: &mut VisualTestContext, n: usize| {
        let mine = left(&root, &store);
        assert_eq!(mine, left(&twin_root, &twin));
        let how = |root: &Path| format!("run-worker CART.1 {}", root.display());
        assert_eq!(workers(&root, n), vec![how(&root); n]);
        assert_eq!(workers(&twin_root, n), vec![how(&twin_root); n]);
        settle(cx);
        mine
    };
    let now = same(cx, 1);
    assert!(now.1.contains(&format!(
        "- Answer: {SUGGESTS} (asked: How long is it kept?)"
    )));
    assert_eq!(now.0.state, State::Working);
    sees(
        cx,
        &format!("reads: Answer: {SUGGESTS} (asked: How long is it kept?)"),
    );
    assert!(at(cx, "asks: How long is it kept?").is_none());

    // Any other answer can be typed.
    for (store, root) in [(&store, &root), (&twin, &twin_root)] {
        let mut r = store.load("CART.1").unwrap();
        r.state = asks(SUGGESTS);
        store.save(&r).unwrap();
        assert_eq!(git(root, &["status", "--porcelain"]), "");
    }
    less_than_a_second(cx);
    click(cx, "own-answer");
    sees(cx, "own-answer is on");
    // Nothing to send yet.
    sees(cx, "answer is off");
    click(cx, "answer");
    assert!(matches!(
        store.load("CART.1").unwrap().state,
        State::Asks(_)
    ));
    click(cx, "words");
    cx.simulate_input("Until they empty it");
    settle(cx);
    click(cx, "answer");
    plumb_run::answer(&twin, "CART", "Until they empty it", &worker(&twin_root)).unwrap();
    let now = same(cx, 2);
    assert!(
        now.1
            .contains("- Answer: Until they empty it (asked: How long is it kept?)")
    );

    // Why it can't be answered is on the page, and the words stay.
    let mut r = store.load("CART.1").unwrap();
    r.state = asks("");
    store.save(&r).unwrap();
    std::fs::write(
        root.join(CART),
        now.1.replace("It looks calm", "It looks quiet"),
    )
    .unwrap();
    less_than_a_second(cx);
    assert!(at(cx, "take-suggestion").is_none());
    click(cx, "words");
    cx.simulate_input("Forever");
    settle(cx);
    click(cx, "answer");
    sees(cx, "page-refused");
    let typed = app.read_with(cx, |app, cx| app.page.typed(cx));
    assert_eq!(typed, "Forever");
}

/// PAGE-4.
#[gpui_kit::test]
fn accept_from_the_page(cx: &mut TestAppContext) {
    let (root, store, mut r) = cart("accept");
    let (twin_root, twin, mut other) = cart("accept-twin");
    proven(&mut r);
    proven(&mut other);
    store.save(&r).unwrap();
    twin.save(&other).unwrap();
    let (app, cx) = opened(&root, cx);

    // One way out: Send back starts the Builder with the words, exactly as typed, and does what
    // `plumb send-back` does to the run, the specs, the ledger and the commits.
    let words = "  Keep it  longer. ";
    let waits = left(&root, &store);
    sees(cx, "send-back is off");
    click(cx, "send-back");
    assert_eq!(left(&root, &store), waits, "not without words");
    click(cx, "words");
    cx.simulate_input(words);
    settle(cx);
    sees(cx, "send-back is on");
    click(cx, "send-back");
    let how = format!("run-worker CART.1 {}", root.display());
    assert_eq!(workers(&root, 1), [how]);
    plumb_run::send_back(&twin, "CART", words, &worker(&twin_root)).unwrap();
    let back = left(&root, &store);
    assert_eq!(back, left(&twin_root, &twin));
    assert_eq!(back.0.words, [words]);
    assert_eq!(
        (back.0.phase, &back.0.state),
        (Phase::Build, &State::Working)
    );

    // The Builder did it and it's proven again. This time it's what the owner wants.
    for (store, r) in [(&store, &r), (&twin, &other)] {
        store.save(r).unwrap();
    }
    less_than_a_second(cx);
    for says in [
        // Each spec's result, its proof and the Validator's words.
        "found: CART-1 Passed",
        "found: test cart_is_kept: passed",
        "found: shows test cart_is_kept ... ok",
        "found: It fails without the change.",
        "picture-sign-up.png",
        "found: shot cart: passed",
        "found: CART-2 You check",
        "tick-CART-2-hand: Owner is off",
    ] {
        sees(cx, says);
    }

    // The change itself is one click away.
    assert!(at(cx, "change").is_none());
    click(cx, "see-change");
    for line in ["diff --git a/cart.ts b/cart.ts", "+keep();"] {
        assert!(at(cx, &format!("change: {line}")).is_some(), "{line}");
    }
    // Beside the page, which stays.
    sees(cx, "accept is off");
    click(cx, "close-change");
    assert!(at(cx, "change").is_none() && at(cx, "card-CART").is_some());

    // Accept can't be pressed before what only a person can check is ticked.
    let before = left(&root, &store);
    sees(cx, "accept is off");
    click(cx, "accept");
    assert_eq!(left(&root, &store), before);
    click(cx, "tick-CART-2-hand: Owner");
    sees(cx, "tick-CART-2-hand: Owner is on");
    sees(cx, "accept is on");
    click(cx, "tick-CART-2-hand: Owner");
    sees(cx, "accept is off");
    click(cx, "tick-CART-2-hand: Owner");

    // Then it merges as `plumb accept` does.
    click(cx, "accept");
    plumb_run::accept(&twin, "CART").unwrap();
    let merged = left(&root, &store);
    assert_eq!(merged, left(&twin_root, &twin));
    assert!(matches!(merged.0.state, State::Merged { .. }));
    assert!(root.join("cart.ts").is_file());
    assert!(merged.2.contains("| CART-1 | built |") && merged.2.contains("| CART-2 | built |"));
    assert!(at(cx, "accept").is_none());
    app.read_with(cx, |app, _| assert!(app.page.refused.is_none()));
}

/// PAGE-5.
#[gpui_kit::test]
fn every_stop_has_a_way_out(cx: &mut TestAppContext) {
    let (root, store, r) = cart("stops");
    let (twin_root, twin, other) = cart("stops-twin");
    let beside = |cx: &mut VisualTestContext, why: &str, way: &str| {
        sees(cx, why);
        sees(cx, &format!("{way} is on"));
    };

    // Two failed checks show both results, and Send back.
    let failed = |r: &Run| {
        let mut r = r.clone();
        (r.phase, r.state) = (Phase::Check, State::Failed);
        let red = |shows: &str| result("CART-1", "test cart_is_kept", Outcome::Failed, shows, None);
        let no = Some((false, "The test never looks at the cart."));
        let weak = result("CART-1", "test cart_is_kept", Outcome::Passed, "ok", no);
        r.tries = vec![vec![red("the cart was empty\nat line 3")], vec![weak]];
        r
    };
    store.save(&failed(&r)).unwrap();
    twin.save(&failed(&other)).unwrap();
    let (_, cx) = opened(&root, cx);
    for says in [
        "try-1: CART-1 Failed",
        "try-1: shows the cart was empty\nat line 3",
        "try-2: CART-1 Failed",
        "try-2: The test never looks at the cart.",
        "agent: Builder",
    ] {
        sees(cx, says);
    }
    // There is room for the words beside the button, as wide as the page allows.
    let (field, back) = (at(cx, "words").unwrap(), at(cx, "send-back").unwrap());
    assert!(field.size.width > px(300.) && field.right() < back.left());
    click(cx, "words");
    cx.simulate_input("Look at the cart");
    settle(cx);
    beside(cx, "try-1", "send-back");
    click(cx, "send-back");
    plumb_run::send_back(&twin, "CART", "Look at the cart", &worker(&twin_root)).unwrap();
    assert_eq!(left(&root, &store), left(&twin_root, &twin));
    assert_eq!(store.load("CART.1").unwrap().words, ["Look at the cart"]);

    // A run that broke off says why, and Go on starts it again as `plumb run` does.
    let stop = |store: &Store, state: State| {
        let mut r = store.load("CART.1").unwrap();
        // The worker before it has to be gone, or Go on is refused.
        for _ in 0..500 {
            if !store.is_live(&r) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        (r.state, r.tell, r.since) = (state, vec![], None);
        store.save(&r).unwrap();
    };
    let broke = || State::Broke {
        why: "claude ended early".into(),
    };
    let refused = || State::Refused {
        why: "CART-1 has another text".into(),
    };
    for (n, (state, why)) in [
        (broke(), "says: claude ended early"),
        // Its worker is gone, as after a restart.
        (
            State::Working,
            "says: Its worker is gone, as after a restart of the Mac. It goes on from where it was.",
        ),
        (
            State::Stopped,
            "says: What was done is kept on the branch plumb/CART.",
        ),
        (State::TimeUp, "says: Going on gives it the same time again."),
        (
            refused(),
            "says: CART-1 has another text\nGoing on lets the Builder put it right.",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        stop(&store, state.clone());
        stop(&twin, state);
        less_than_a_second(cx);
        beside(cx, why, "go-on");
        click(cx, "go-on");
        plumb_run::start(&twin, Some("CART"), &worker(&twin_root)).unwrap();
        assert_eq!(left(&root, &store), left(&twin_root, &twin));
        assert_eq!(store.load("CART.1").unwrap().state, State::Working);
        assert_eq!(workers(&root, n + 2).len(), n + 2);
    }

    // What the Master holds says its reason, and Lift lifts it as `plumb lift` does.
    for store in [&store, &twin] {
        let r = store.load("CART.1").unwrap();
        std::fs::remove_dir_all(store.dir(&r)).unwrap();
        let hold = Hold {
            why: "It changes the same screen as LATER.".into(),
            lifted: false,
            done: Default::default(),
        };
        let holds = BTreeMap::from([("CART".to_owned(), hold)]);
        store.save_holds(&holds).unwrap();
    }
    less_than_a_second(cx);
    beside(cx, "says: It changes the same screen as LATER.", "lift");
    sees(cx, "master: Hold. It changes the same screen as LATER.");
    sees(cx, "agent: Held by Master");
    click(cx, "lift");
    plumb_run::lift(&twin, "CART").unwrap();
    assert!(store.holds().unwrap()["CART"].lifted);
    assert_eq!(store.holds().unwrap(), twin.holds().unwrap());
    assert!(at(cx, "lift").is_none());
    sees(cx, "master: Allowed to run. You lifted its hold.");
}

/// PAGE-7.
#[gpui_kit::test]
fn build_from_the_page(cx: &mut TestAppContext) {
    // CART and FIRST are ready, and FIRST is first in line. NEXT and THEN wait for it.
    let ready = |name: &str| {
        let (root, store, r) = cart(name);
        std::fs::remove_dir_all(store.dir(&r)).unwrap();
        std::fs::remove_dir_all(store.copy("CART")).unwrap();
        git(&root, &["branch", "-q", "-D", &r.branch()]);
        let mut ledger = std::fs::read_to_string(root.join(LEDGER)).unwrap();
        for (id, needs) in [("FIRST", ""), ("NEXT", "FIRST"), ("THEN", "FIRST")] {
            let text = format!(
                "---\nid: {id}\ngoals: [G]\nneeds: [{needs}]\n---\n\n# The {id} one\n\nA line.\n\n## Specs\n\n- **{id}-1** It works.\n  - Done when: it does.\n  - Checked by: test a\n"
            );
            let file = format!("intent/features/{}.md", id.to_lowercase());
            std::fs::write(root.join(file), text).unwrap();
            ledger += &format!("| {id}-1 | agreed | 2026-01-01 | PR #1 |\n");
        }
        std::fs::write(root.join(LEDGER), ledger).unwrap();
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-q", "-m", "Agree more"]);
        let ws = plumb_core::Workspace::open(&root).unwrap();
        let next = plumb_core::stage::next(ws.graph()).ready;
        let next: Vec<String> = next.iter().map(|r| r.id.to_string()).collect();
        assert_eq!(next, ["FIRST", "CART"]);
        (root, store)
    };
    let (root, store) = ready("build");
    let (twin_root, twin) = ready("build-twin");
    let (app, cx) = opened(&root, cx);
    // A card can be out of sight, at the right.
    let show = |cx: &mut VisualTestContext, id: &str| {
        app.update_in(cx, |app, w, cx| app.open_page(&id.into(), w, cx));
        settle(cx);
    };
    let names = |s: &Store| s.all().iter().map(Run::name).collect::<Vec<_>>();
    let log = root.with_extension("worker.log");

    // It's there for what is ready, the first in line or not, and for nothing else.
    sees(cx, "build is on");
    click(cx, "card-FIRST");
    assert!(at(cx, "page-FIRST").is_some() && at(cx, "build is on").is_some());
    for (id, stage) in [
        ("LATER", "Discussion"),
        ("NEXT", "Decided"),
        ("BASE", "Done"),
    ] {
        show(cx, id);
        let card = at(cx, &format!("card-{id}")).unwrap();
        let column = at(cx, &format!("column-{stage}")).unwrap();
        assert!(column.contains(&card.origin), "{id} isn't in {stage}");
        assert!(at(cx, &format!("page-{id}")).is_some());
        assert!(at(cx, "build").is_none(), "{id} is in {stage}");
    }
    click(cx, "card-CART");

    // It's off, says why, and does nothing.
    let cannot = |cx: &mut VisualTestContext, why: &str| {
        less_than_a_second(cx);
        sees(cx, "build is off");
        sees(cx, &format!("no build: {why}"));
        let before = names(&store);
        click(cx, "build");
        assert_eq!(names(&store), before);
        assert!(!log.exists(), "a worker was started");
        assert!(at(cx, "page-refused").is_none());
    };
    let can = |cx: &mut VisualTestContext| {
        less_than_a_second(cx);
        sees(cx, "build is on");
        for why in [BUILT, PAUSED] {
            assert!(at(cx, &format!("no build: {why}")).is_none());
        }
    };
    const BUILT: &str = "FIRST is being built. One at a time.";
    const PAUSED: &str = "The agents are paused. Resume them first.";

    // While another one is built, from the Master's look to the last check.
    let mut first = run("FIRST", Phase::Master, State::Working);
    for phase in [Phase::Master, Phase::Build, Phase::Check] {
        (first.phase, first.since) = (phase, Some(now()));
        store.save(&first).unwrap();
        less_than_a_second(cx);
        show(cx, "FIRST");
        assert!(at(cx, "page-FIRST").is_some() && at(cx, "build").is_none());
        show(cx, "CART");
        cannot(cx, BUILT);
    }
    // One that has come to rest is in nobody's way, whatever it waits for.
    for (phase, state) in [
        (Phase::Build, State::Stopped),
        (Phase::Build, asks("Yes.")),
        (Phase::Check, State::Failed),
        (Phase::Accept, State::Waiting),
    ] {
        (first.phase, first.state, first.since) = (phase, state, None);
        store.save(&first).unwrap();
        less_than_a_second(cx);
        show(cx, "FIRST");
        assert!(at(cx, "page-FIRST").is_some() && at(cx, "build").is_none());
        show(cx, "CART");
        can(cx);
    }
    std::fs::remove_dir_all(store.dir(&first)).unwrap();

    // While the agents are paused, until they're resumed.
    click(cx, "pause");
    click(cx, "item-Let them finish their step");
    cannot(cx, PAUSED);
    click(cx, "resume");
    can(cx);

    // Build starts this one, not the first in line, and leaves what `plumb run CART` leaves.
    assert_eq!(names(&store), Vec::<String>::new());
    click(cx, "build");
    assert!(at(cx, "page-refused").is_none());
    plumb_run::start(&twin, Some("CART"), &worker(&twin_root)).unwrap();
    let (mine, by_command) = (left(&root, &store), left(&twin_root, &twin));
    assert_eq!(mine, by_command);
    assert!(mine.0.named && mine.0.state == State::Working);
    assert_eq!(
        (names(&store), names(&twin)),
        (vec!["CART.1".into()], vec!["CART.1".into()])
    );
    for root in [&root, &twin_root] {
        let how = format!("run-worker CART.1 {}", root.display());
        assert_eq!(workers(root, 1), [how]);
    }
    let copy = store.copy("CART");
    assert_eq!(
        git(&copy, &["branch", "--show-current"]).trim(),
        "plumb/CART"
    );

    // While its worker is at it, the page follows that and has no Build.
    let mut r = store.load("CART.1").unwrap();
    r.since = Some(now());
    store.save(&r).unwrap();
    less_than_a_second(cx);
    sees(cx, "stop is on");
    assert!(at(cx, "build").is_none());
}

/// PAGE-6, with LOOK-2's sizes: every button on the page is as high as the first Plumb's, and
/// the field for your words is as high as the buttons beside it.
#[gpui_kit::test]
fn the_page_has_the_first_look(cx: &mut TestAppContext) {
    let (root, store, mut r) = cart("look");
    r.state = asks("Thirty days.");
    store.save(&r).unwrap();
    let (_, cx) = opened(&root, cx);
    let high = |cx: &mut VisualTestContext, what: &str| {
        let b = at(cx, what).unwrap_or_else(|| panic!("no {what} on the screen"));
        b.size.height
    };
    let button = px(plumb_ui::tokens::size::BUTTON_HEIGHT);
    assert_eq!(button, px(24.));
    for what in ["answer", "panel-source"] {
        assert_eq!(high(cx, what), button, "{what}");
    }
    click(cx, "own-answer");
    assert_eq!(high(cx, "words"), button, "the field");

    proven(&mut r);
    store.save(&r).unwrap();
    less_than_a_second(cx);
    for what in ["accept", "see-change", "send-back", "words"] {
        assert_eq!(high(cx, what), button, "{what}");
    }
}
