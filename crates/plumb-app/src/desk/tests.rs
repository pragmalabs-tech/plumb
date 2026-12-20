use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use plumb_run::desk::clock;
use plumb_run::store::{Hold, now};
use plumb_run::{Phase, Question, Run, State, Store};

use crate::agents::open;
use crate::app::{Goto, Mode, Plumb, View};
use crate::page::tests::{Acts, cart, click, less_than_a_second, proven, worker, workers};
use crate::testing::{LEDGER, app, at, git, repo, settle, stages};

type App = Entity<Plumb>;

fn sees(cx: &mut VisualTestContext, what: &str) {
    let b = at(cx, what).unwrap_or_else(|| panic!("no {what} on the screen"));
    assert!(b.size.height > px(0.), "{what}");
}

fn no(cx: &mut VisualTestContext, what: &str) {
    assert!(at(cx, what).is_none(), "{what} is on the screen");
}

fn view(app: &App, cx: &mut VisualTestContext, view: View) {
    let button = match view {
        View::Project => "view-project",
        View::Board => "view-board",
        View::Agents => "view-agents",
        // Not a view to choose: it's where a file opens.
        View::Read => {
            app.update_in(cx, |app, w, cx| app.switch_view(view, w, cx));
            return settle(cx);
        }
    };
    click(cx, button);
    assert_eq!(app.read_with(cx, |app, _| app.view), view);
}

/// DESK-1.
#[gpui_kit::test]
fn add_an_idea(cx: &mut TestAppContext) {
    let (root, store, _) = cart("idea");
    let runs =
        || std::fs::read_to_string(store.dir(&store.load("CART.1").unwrap()).join("run.json"));
    let (before, commits) = (runs().unwrap(), git(&root, &["log", "--format=%H"]));
    cx.update(|cx| cx.bind_keys(crate::app::keymap()));
    let (app, cx) = app(&root, View::Project, cx);
    let file = |n: usize| root.join(format!("intent/ideas/idea-{n}.md"));

    // From any screen: the three views, a file, its Source, and the terminal.
    let source = |app: &App, cx: &mut VisualTestContext| {
        app.update_in(cx, |app, w, cx| {
            app.open("intent/features/cart.md", Goto::Top, w, cx);
            if app.tabs[app.active].mode == Mode::Rendered {
                app.toggle_source(w, cx);
            }
        });
        settle(cx);
    };
    let words = [
        "Pay with one tap",
        "“Later”: a list — it's *mine*",
        "Third",
        "Fourth",
        "Fifth",
        "Sixth",
    ];
    for (i, line) in words.iter().enumerate() {
        let n = i + 1;
        match i {
            0 => view(&app, cx, View::Project),
            1 => view(&app, cx, View::Board),
            2 => view(&app, cx, View::Agents),
            3 => {
                app.update_in(cx, |app, w, cx| {
                    app.open("intent/features/cart.md", Goto::Top, w, cx)
                });
                settle(cx);
            }
            4 => source(&app, cx),
            _ => {
                app.update_in(cx, |app, w, cx| app.toggle_terminal(w, cx));
                settle(cx);
            }
        }
        // As high as the buttons beside it, and level with them.
        let field = at(cx, "idea").unwrap();
        for beside in ["view-board", "add-idea", "pause"] {
            let b = at(cx, beside).unwrap();
            assert_eq!((field.top(), field.size.height), (b.top(), b.size.height));
        }
        assert_eq!(field.size.height, px(24.));
        let shows = app.read_with(cx, |app, _| app.view);
        cx.simulate_keystrokes("cmd-n");
        settle(cx);
        cx.simulate_input(line);
        settle(cx);
        assert!(!file(n).exists(), "not before Enter");
        // No step of anything in the background is needed: the file is there with the key itself.
        cx.simulate_keystrokes("enter");
        let text = std::fs::read_to_string(file(n)).unwrap_or_else(|e| {
            panic!(
                "{line}: {e} {:?}",
                app.read_with(cx, |a, _| a.notice.clone())
            )
        });
        assert!(text.ends_with(&format!("\n{line}\n")), "{text}");
        assert!(
            text.starts_with(&format!("---\nid: IDEA-{n}\ndate: 20")),
            "{text}"
        );
        settle(cx);
        // Whoever was somewhere stays there.
        assert_eq!(app.read_with(cx, |app, _| app.view), shows);

        // It's a card on the board, with the words as typed, and waits there.
        view(&app, cx, View::Board);
        less_than_a_second(cx);
        // A long column shows the rest on a click.
        if at(cx, &format!("card-IDEA-{n}")).is_none() {
            click(cx, "more-Idea");
        }
        let card = at(cx, &format!("card-IDEA-{n}")).expect("a card");
        assert!(at(cx, "column-Idea").unwrap().contains(&card.origin));
        let title = app.read_with(cx, |app, _| {
            app.board.card(&format!("IDEA-{n}")).unwrap().title.clone()
        });
        assert_eq!(title, *line);
    }

    // Nothing to save is nothing saved.
    cx.simulate_keystrokes("cmd-n");
    cx.simulate_input("   ");
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert!(!file(words.len() + 1).exists());

    // No agent was started or told, and nothing else was written or committed.
    assert!(!root.with_extension("worker.log").exists());
    assert_eq!(runs().unwrap(), before);
    assert!(crate::agents::open(&root).unwrap().all().len() == 1);
    assert_eq!(git(&root, &["log", "--format=%H"]), commits);
    assert_eq!(git(&root, &["status", "--porcelain"]), "?? intent/ideas/\n");
}

fn question(q: &str) -> State {
    State::Asks(Question {
        question: q.into(),
        ..Question::default()
    })
}

/// DESK-2.
#[gpui_kit::test]
fn needs_you_is_counted(cx: &mut TestAppContext) {
    // One of each: TALK and ARGUE are discussions, ASKS asks, FAILED failed its checks and PROVEN
    // is a result. What is built, held, ready, done or only an idea doesn't wait for the owner.
    let root = stages("desk-needs", |_| "G");
    let cx2 = &mut cx.clone();
    {
        let (app, cx) = app(&root, View::Project, cx);
        for v in [View::Project, View::Board, View::Agents, View::Read] {
            view(&app, cx, v);
            sees(cx, "needs: 5");
        }
        // TALK comes first, because BLOCKED waits for it. The others follow from the nearest to done.
        for id in ["TALK", "PROVEN", "FAILED", "ASKS", "ARGUE", "TALK"] {
            click(cx, "needs");
            sees(cx, &format!("page-{id}"));
            sees(cx, "needs: 5");
        }
        // Each kind counts by itself.
        let store = open(&root).unwrap();
        for (i, id) in ["ASKS", "FAILED", "PROVEN"].iter().enumerate() {
            std::fs::remove_dir_all(store.dir(&store.load(&format!("{id}.1")).unwrap())).unwrap();
            less_than_a_second(cx);
            sees(cx, &format!("needs: {}", 4 - i));
        }
    }

    // It goes down with each decision, made where the owner makes it. LATER is being discussed
    // the whole time, and waits for CART, so CART is first. An answer:
    let cx3 = &mut cx2.clone();
    {
        let (root, store, mut r) = cart("needs-answer");
        r.state = question("How long is it kept?");
        store.save(&r).unwrap();
        let (_, cx) = app(&root, View::Agents, cx2);
        cx.simulate_resize(size(px(1440.), px(2000.)));
        settle(cx);
        sees(cx, "needs: 2");
        click(cx, "needs");
        sees(cx, "page-CART");
        click(cx, "words");
        cx.simulate_input("A month.");
        settle(cx);
        click(cx, "answer");
        no(cx, "page-refused");
        sees(cx, "needs: 1");
    }
    let (root, store, mut r) = cart("needs");
    let (app, cx) = app(&root, View::Board, cx3);
    cx.simulate_resize(size(px(1440.), px(2000.)));
    click(cx, "card-CART");
    let waits = |cx: &mut VisualTestContext, r: &Run| {
        store.save(r).unwrap();
        less_than_a_second(cx);
        sees(cx, "needs: 2");
    };
    // Failed checks, sent back.
    (r.phase, r.state) = (Phase::Check, State::Failed);
    waits(cx, &r);
    click(cx, "words");
    cx.simulate_input("Keep it.");
    settle(cx);
    click(cx, "send-back");
    sees(cx, "needs: 1");
    // A result, accepted.
    proven(&mut r);
    waits(cx, &r);
    click(cx, "tick-CART-2-hand: Owner");
    click(cx, "accept");
    no(cx, "page-refused");
    sees(cx, "needs: 1");
    // A discussion, agreed.
    let later = "intent/features/later.md";
    let text = std::fs::read_to_string(root.join(later)).unwrap();
    let whole = format!("{text}  - Done when: it takes a second.\n  - Checked by: test quick\n");
    let project = app.read_with(cx, |app, _| app.project.clone()).unwrap();
    project
        .update(cx, |p, cx| p.save(later, whole, cx))
        .unwrap();
    less_than_a_second(cx);
    click(cx, "needs");
    sees(cx, "page-LATER");
    click(cx, "agree");
    no(cx, "page-refused");
    sees(cx, "needs: 0");
    // Then there is nowhere to go.
    click(cx, "needs");
    sees(cx, "page-LATER");
}

/// The stand-in for `claude`. The Master clears everything it's asked about and the Validator finds
/// it all proven. The Builder does a first half in one step that the test ends, and the rest after.
const CLAUDE: &str = r#"#!/bin/sh
[ ! -f "$ACTS/over" ] || exit 1
p=$(cat)
was=""; tools=""; resumed=""
for a in "$@"; do
  [ "$was" = --tools ] && tools=$a
  [ "$was" = --resume ] && resumed=$a
  was=$a
done
list=$(printf '%s' "$tools" | sed 's/,/","/g')
echo '{"type":"system","subtype":"init","session_id":"one","tools":["'$list'","StructuredOutput"]}'
answer() { echo '{"type":"result","subtype":"success","is_error":false,"result":"","structured_output":'"$1"'}'; }
ids() { printf '%s\n' "$p" | sed -n "$1"; }
case "$p" in
*"You are the Master"*)
  all=$(ids 's/^[0-9]*\. \([A-Z]*\), .*/{"id":"\1","clear":true,"why":"Free."}/p' | paste -sd, -)
  answer '{"features":['"$all"']}'; exit;;
*"You are the Validator"*)
  all=$(ids 's/^- \*\*\([A-Z]*-[0-9]*\)\*\*.*/{"id":"\1","proven":true,"why":"It would fail."}/p' | paste -sd, -)
  answer '{"specs":['"$all"']}'; exit;;
esac
of=$(basename "$(pwd)")
echo "$of $resumed" >> "$ACTS/builds"
if [ ! -f half.txt ]; then
  echo '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"1","name":"Edit","input":{"file_path":"half.txt"}}]}}'
  echo half > half.txt
  until [ -f "$ACTS/go.$of" ]; do [ ! -f "$ACTS/over" ] || exit 1; sleep 0.02; done
  echo '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"1","content":"ok"}]}}'
  sleep 0.5
fi
echo whole > whole.txt
git add -A && git commit -q -m "Make the whole of it"
answer '{"outcome":"done"}'
"#;

/// ANT, BEE and CAT can be built, in that order.
fn three(name: &str) -> (PathBuf, Store, Acts) {
    let feature = |id: &str| {
        let text = format!(
            "---\nid: {id}\ngoals: [G]\n---\n\n# The {id} one\n\nA line.\n\n## Specs\n\n- **{id}-1** It is whole.\n  - Done when: both halves are there.\n  - Checked by: command grep -q whole whole.txt\n"
        );
        (format!("intent/features/{}.md", id.to_lowercase()), text)
    };
    let rows =
        ["ANT", "BEE", "CAT"].map(|id| format!("| {id}-1 | agreed | 2026-01-01 | PR #1 |\n"));
    let files = [
        feature("ANT"),
        feature("BEE"),
        feature("CAT"),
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
            format!(
                "# L\n\n| Spec | Status | Since | Evidence |\n|---|---|---|---|\n{}",
                rows.concat()
            ),
        ),
    ];
    let root = repo(&format!("desk-{name}"), &files);
    let store = open(&root).unwrap();
    let acts = Acts::played(&root, CLAUDE);
    (root, store, acts)
}

impl Acts {
    /// Ends the step that the Builder of a feature is at.
    fn go(&self, id: &str) {
        std::fs::write(self.0.join(format!("go.{id}")), "").unwrap();
    }

    /// Each time a Builder was started: the feature, and the session it goes on with.
    fn builds(&self) -> Vec<String> {
        let all = std::fs::read_to_string(self.0.join("builds")).unwrap_or_default();
        all.lines().map(|l| l.trim().to_owned()).collect()
    }
}

/// Lets the app's clock go as fast as the workers' until something is so.
fn wait(cx: &mut VisualTestContext, what: &str, is: impl Fn(&mut VisualTestContext) -> bool) {
    let (began, mut told) = (Instant::now(), Duration::ZERO);
    while !is(cx) {
        std::thread::sleep(Duration::from_millis(20));
        let real = began.elapsed();
        assert!(real < Duration::from_secs(30), "waited too long for {what}");
        cx.executor().advance_clock(real - told);
        told = real;
        settle(cx);
    }
}

/// Three seconds in which nothing that can start by itself doesn't.
fn a_while(cx: &mut VisualTestContext) {
    for _ in 0..6 {
        cx.executor().advance_clock(Duration::from_millis(500));
        settle(cx);
    }
}

fn runs(store: &Store) -> Vec<String> {
    store.all().iter().map(Run::name).collect()
}

fn state(store: &Store, name: &str) -> Option<(Phase, State)> {
    store.load(name).ok().map(|r| (r.phase, r.state))
}

fn waits(store: &Store, name: &str) -> bool {
    state(store, name) == Some((Phase::Accept, State::Waiting))
}

/// DESK-3.
#[gpui_kit::test]
fn next_starts_by_itself(cx: &mut TestAppContext) {
    let (root, store, acts) = three("next");
    let (other_root, other, _) = cart("desk-off");
    std::fs::remove_dir_all(other.dir(&other.load("CART.1").unwrap())).unwrap();
    // The order is the one of `plumb next`.
    let g = plumb_core::Workspace::open(&root).unwrap();
    let next: Vec<String> = plumb_core::stage::next(g.graph())
        .ready
        .iter()
        .map(|r| r.id.to_string())
        .collect();
    assert_eq!(next, ["ANT", "BEE", "CAT"]);

    // It's off until the owner turns it on.
    let (app, cx) = app(&root, View::Board, cx);
    a_while(cx);
    sees(cx, "next-by-itself is off");
    assert_eq!(runs(&store), Vec::<String>::new());

    // On: the first starts. From here on nothing is pressed.
    click(cx, "next-by-itself");
    sees(cx, "next-by-itself is on");
    wait(cx, "ANT", |_| acts.builds() == ["ANT"]);
    // Only one is built at a time, however long it takes, and from whatever view.
    for v in [View::Project, View::Agents, View::Read] {
        view(&app, cx, v);
        a_while(cx);
        assert_eq!(runs(&store), ["ANT.1"]);
    }
    acts.go("ANT");
    wait(cx, "BEE", |_| acts.builds() == ["ANT", "BEE"]);
    // It started after ANT reached Accept, and not before.
    assert!(waits(&store, "ANT.1"));
    let (one, two) = (store.load("ANT.1").unwrap(), store.load("BEE.1").unwrap());
    assert!(one.heard <= two.started, "BEE started while ANT was built");
    a_while(cx);
    assert_eq!(runs(&store).len(), 2);

    // Off again: what runs goes on to the end, and the next one doesn't start.
    view(&app, cx, View::Board);
    click(cx, "next-by-itself");
    acts.go("BEE");
    wait(cx, "BEE's end", |_| waits(&store, "BEE.1"));
    a_while(cx);
    assert_eq!(runs(&store).len(), 2);
    assert_eq!(acts.builds(), ["ANT", "BEE"]);

    // It's for this repo. Another one, where CART can be built, has it off as before.
    click(cx, "next-by-itself");
    wait(cx, "CAT", |_| acts.builds() == ["ANT", "BEE", "CAT"]);
    app.update_in(cx, |app, w, cx| app.open_project(other_root.clone(), w, cx));
    settle(cx);
    view(&app, cx, View::Board);
    sees(cx, "next-by-itself is off");
    a_while(cx);
    assert_eq!(runs(&other), Vec::<String>::new());
    assert!(!other_root.with_extension("worker.log").exists());
    acts.go("CAT");
    acts.until(|| waits(&store, "CAT.1"), "CAT's end");
}

/// What the owner has: every file of the repo, its runs and its copies, and the commits. Not the two
/// files of the desk itself.
fn kept(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut all = BTreeMap::new();
    let mut todo = vec![root.to_owned(), root.with_extension("state")];
    while let Some(dir) = todo.pop() {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            let name = e.file_name();
            if [".git", "desk.json", "left.json"]
                .iter()
                .any(|n| name == *n)
            {
                continue;
            }
            if p.is_dir() {
                todo.push(p);
            } else {
                all.insert(p.clone(), std::fs::read(&p).unwrap());
            }
        }
    }
    let commits = git(root, &["log", "--all", "--format=%H %D"]);
    all.insert("commits".into(), commits.into_bytes());
    all
}

/// Presses a button that starts an agent while everything is paused: it's refused, and nothing
/// starts or is lost. Once resumed the very same press, with nothing typed again, starts it. So it
/// was only the pause that refused it.
fn only_the_pause_refuses(cx: &mut VisualTestContext, root: &Path, button: &str) {
    let log = root.with_extension("worker.log");
    let started = || {
        let log = std::fs::read_to_string(&log).unwrap_or_default();
        log.lines().count()
    };
    let n = started();
    click(cx, "pause");
    click(cx, "item-Let them finish their step");
    sees(cx, "resume");
    let before = kept(root);
    click(cx, button);
    sees(cx, "page-refused");
    a_while(cx);
    // Time for a worker that shouldn't be there to say so.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(started(), n, "{button} started an agent");
    let after = kept(root);
    let changed: Vec<_> = before
        .keys()
        .chain(after.keys())
        .filter(|p| before.get(*p) != after.get(*p))
        .collect();
    assert!(changed.is_empty(), "{button} changed {changed:?}");
    click(cx, "resume");
    sees(cx, "pause");
    assert_eq!(started(), n, "Resume started what never ran");
    click(cx, button);
    no(cx, "page-refused");
    assert_eq!(workers(root, n + 1).len(), n + 1, "{button}");
    // The stand-in ends as soon as it has said so.
    std::thread::sleep(Duration::from_millis(100));
}

/// Every way to start an agent from a page: an answer, a result sent back, a discussion begun, and
/// one that goes on.
fn no_page_starts_while_paused(cx: &mut TestAppContext) {
    let (root, store, mut r) = cart("paused");
    r.state = question("How long is it kept?");
    store.save(&r).unwrap();
    let (_, cx) = app(&root, View::Board, cx);
    cx.simulate_resize(size(px(1440.), px(2000.)));
    settle(cx);
    let types = |cx: &mut VisualTestContext, words: &str| {
        click(cx, "words");
        cx.simulate_input(words);
        settle(cx);
    };

    click(cx, "card-CART");
    types(cx, "A month.");
    only_the_pause_refuses(cx, &root, "answer");
    let r = store.load("CART.1").unwrap();
    assert!(r.tell.concat().contains("The owner answered: A month."));

    for (phase, state) in [
        (Phase::Accept, State::Waiting),
        (Phase::Check, State::Failed),
    ] {
        let mut r = store.load("CART.1").unwrap();
        (r.phase, r.state) = (phase, state);
        store.save(&r).unwrap();
        less_than_a_second(cx);
        types(cx, "Keep it longer.");
        only_the_pause_refuses(cx, &root, "send-back");
    }
    assert_eq!(
        store.load("CART.1").unwrap().words,
        ["Keep it longer.", "Keep it longer."]
    );

    click(cx, "card-LATER");
    types(cx, "Make it quicker.");
    only_the_pause_refuses(cx, &root, "send");
    // The stand-in for the worker has ended already, as one that broke off.
    less_than_a_second(cx);
    only_the_pause_refuses(cx, &root, "go-on");
    let (talk, _) = plumb_run::shape::talk(&store, "LATER").unwrap();
    assert!(
        talk.tell
            .concat()
            .contains("The owner says: Make it quicker.")
    );
    // The same when the Shaper has answered and the owner says more.
    let mut talk = talk;
    talk.rest(State::Waiting, 0);
    store.save(&talk).unwrap();
    less_than_a_second(cx);
    types(cx, "And calmer.");
    only_the_pause_refuses(cx, &root, "send");
}

/// DESK-4.
#[gpui_kit::test]
fn pause_loses_nothing(cx: &mut TestAppContext) {
    no_page_starts_while_paused(&mut cx.clone());
    let (root, store, acts) = three("pause");
    let copy = |id: &str| store.copy(id);
    let cx2 = &mut cx.clone();
    {
        let (app, cx) = app(&root, View::Board, cx);
        click(cx, "next-by-itself");
        wait(cx, "ANT", |_| {
            acts.builds() == ["ANT"] && copy("ANT").join("half.txt").exists()
        });

        // The owner chooses: let what runs finish its step, or stop it.
        click(cx, "pause");
        sees(cx, "item-Let them finish their step");
        sees(cx, "item-Stop them now");
        no(cx, "resume");
        assert!(!store.desk().unwrap().paused);
        click(cx, "item-Let them finish their step");
        sees(cx, "resume");
        no(cx, "pause");
        // It's still at its step.
        a_while(cx);
        assert_eq!(state(&store, "ANT.1"), Some((Phase::Build, State::Working)));

        // Plumb is quit in the middle of it.
        cx.update(|w, _| w.remove_window());
        drop(app);
        cx.run_until_parked();
    }

    // The step ends with nobody there, and so does the work, with the session and what was done.
    acts.go("ANT");
    acts.until(
        || state(&store, "ANT.1") == Some((Phase::Build, State::Stopped)),
        "ANT at rest",
    );
    let rests = store.load("ANT.1").unwrap();
    assert!(rests.by_pause && rests.session.as_deref() == Some("one"));
    assert!(copy("ANT").join("half.txt").exists());
    assert!(!copy("ANT").join("whole.txt").exists());

    // Plumb is opened again. It's still paused, and nothing starts: not by itself, though that is
    // on, and not when it's asked for.
    let (_, cx) = app(&root, View::Board, cx2);
    sees(cx, "resume");
    sees(cx, "next-by-itself is on");
    a_while(cx);
    for id in [None, Some("ANT"), Some("BEE")] {
        let no = plumb_run::start(&store, id, &worker(&root)).map(drop);
        assert!(no.unwrap_err().contains("paused"));
    }
    assert_eq!(
        (runs(&store), acts.builds()),
        (vec!["ANT.1".into()], vec!["ANT".into()])
    );

    // Resume goes on from there: the same run, in the same session, with the half that was done.
    click(cx, "resume");
    sees(cx, "pause");
    wait(cx, "ANT again", |_| acts.builds().len() > 1);
    assert_eq!(acts.builds(), ["ANT", "ANT one"]);
    // It ends as if nothing had happened, and then the next one starts.
    wait(cx, "BEE", |_| acts.builds().len() > 2);
    assert!(waits(&store, "ANT.1"));
    let files = git(&root, &["ls-tree", "--name-only", "plumb/ANT"]);
    assert!(
        files.contains("half.txt") && files.contains("whole.txt"),
        "{files}"
    );
    assert_eq!(runs(&store), ["ANT.1", "BEE.1"]);

    // The other choice: what runs is stopped at once, in the middle of its step.
    wait(cx, "BEE's half", |_| copy("BEE").join("half.txt").exists());
    click(cx, "pause");
    click(cx, "item-Stop them now");
    sees(cx, "resume");
    assert_eq!(state(&store, "BEE.1"), Some((Phase::Build, State::Stopped)));
    acts.go("BEE");
    a_while(cx);
    std::thread::sleep(Duration::from_secs(1));
    assert!(!copy("BEE").join("whole.txt").exists(), "it went on");
    assert!(copy("BEE").join("half.txt").exists());
    assert_eq!(acts.builds().len(), 3);
    click(cx, "resume");
    wait(cx, "BEE's end", |_| waits(&store, "BEE.1"));
    assert_eq!(acts.builds()[3], "BEE one");
    let files = git(&root, &["ls-tree", "--name-only", "plumb/BEE"]);
    assert!(
        files.contains("half.txt") && files.contains("whole.txt"),
        "{files}"
    );
    acts.go("CAT");
    wait(cx, "CAT's end", |_| waits(&store, "CAT.1"));
}

/// DESK-5. How it looks is checked by a picture.
#[gpui_kit::test]
fn since_you_left(cx: &mut TestAppContext) {
    let root = stages("desk-away", |_| "G");
    let store = open(&root).unwrap();
    let cx2 = &mut cx.clone();
    let features = [
        "EMPTY", "TALK", "ARGUE", "BLOCKED", "WRONG", "HELD", "FIRST", "SECOND", "BUILDS", "ASKS",
        "CHECKS", "FAILED", "PROVEN", "OVER",
    ];
    let listed = |cx: &mut VisualTestContext| -> Vec<&str> {
        let all = features.into_iter();
        all.filter(|id| at(cx, &format!("since-{id}")).is_some())
            .collect()
    };
    let save = |id: &str, f: &dyn Fn(&mut Run)| {
        let mut r = store.load(&format!("{id}.1")).unwrap();
        f(&mut r);
        store.save(&r).unwrap();
    };
    {
        // The first time there is no "since".
        let (app, cx) = app(&root, View::Board, cx);
        cx.simulate_resize(size(px(1440.), px(1400.)));
        cx.update(|w, _| w.activate_window());
        less_than_a_second(cx);
        no(cx, "since-you-left");
        no(cx, "since");

        // Away and back with nothing new, though the Builder went on in the same step: no page.
        cx.deactivate_window();
        save("BUILDS", &|r| {
            r.step = "Edit other.ts".into();
            r.worked += 600;
        });
        less_than_a_second(cx);
        cx.update(|w, _| w.activate_window());
        less_than_a_second(cx);
        no(cx, "since-you-left");
        no(cx, "since");

        // This time things happen. Nothing is shown while nobody looks.
        cx.deactivate_window();
        let left = store.left().unwrap().at;
        save("BUILDS", &|r| {
            r.phase = Phase::Accept;
            r.rest(State::Waiting, 0);
        });
        save("CHECKS", &|r| r.state = question("Which browser?"));
        save("ASKS", &|r| {
            r.state = State::Working;
            r.since = Some(now());
        });
        let hold = Hold {
            why: "It needs a design.".into(),
            lifted: false,
            done: Default::default(),
        };
        let mut holds = store.holds().unwrap();
        holds.insert("SECOND".into(), hold);
        store.save_holds(&holds).unwrap();
        less_than_a_second(cx);
        no(cx, "since-you-left");
        cx.update(|w, _| w.activate_window());
        less_than_a_second(cx);
        sees(cx, "since-you-left");
        let time = clock(left, "%H:%M").unwrap();
        sees(cx, &format!("since: Since today, {time}"));
        // Beside the board, and only what changed: what finished, what moves, what waits.
        sees(cx, "card-FIRST");
        let news = [
            (
                "Finished",
                "BUILDS",
                "passed every check and waits for you to accept it.",
            ),
            ("Moving", "ASKS", "is being built."),
            (
                "Stopped, waiting for you",
                "CHECKS",
                "has a question: Which browser?",
            ),
            (
                "On hold",
                "SECOND",
                "is held by the Master: It needs a design.",
            ),
        ];
        for (part, id, says) in news {
            let part = at(cx, &format!("since: {part}")).expect(part);
            let line = at(cx, &format!("since: {id} {says}")).unwrap_or_else(|| panic!("{id}"));
            assert!(part.contains(&line.center()), "{id}");
        }
        let mut want: Vec<&str> = news.iter().map(|n| n.1).collect();
        want.sort_by_key(|id| features.iter().position(|f| f == id));
        assert_eq!(listed(cx), want);

        // Each line opens its feature, and the list is one click away again.
        for (_, id, _) in news {
            click(cx, &format!("since-{id}"));
            sees(cx, &format!("page-{id}"));
            no(cx, "since-you-left");
            click(cx, "since");
            sees(cx, "since-you-left");
            no(cx, &format!("page-{id}"));
        }
        click(cx, "close-since");
        no(cx, "since-you-left");

        // Once seen it's no news any more.
        cx.deactivate_window();
        less_than_a_second(cx);
        cx.update(|w, _| w.activate_window());
        less_than_a_second(cx);
        no(cx, "since-you-left");
        no(cx, "since");

        cx.update(|w, _| w.remove_window());
        drop(app);
        cx.run_until_parked();
    }

    // Being closed is being away too, and a merge made elsewhere counts.
    let ledger = std::fs::read_to_string(root.join(LEDGER)).unwrap();
    let more = format!("{ledger}| FIRST-1 | built | 2026-01-09 | PR #2 |\n");
    std::fs::write(root.join(LEDGER), more).unwrap();
    let (_, cx) = app(&root, View::Project, cx2);
    cx.simulate_resize(size(px(1440.), px(1400.)));
    less_than_a_second(cx);
    sees(cx, "since-you-left");
    sees(cx, "since: FIRST is done.");
    // BLOCKED waits for one less. What was seen before isn't there.
    assert_eq!(listed(cx), ["BLOCKED", "FIRST"]);
}

/// The fixture, as a repo of its own. Its issues are there on purpose.
fn shopfront(name: &str) -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront");
    let mut files: Vec<(String, String)> = Vec::new();
    let mut todo = vec![from.clone()];
    while let Some(dir) = todo.pop() {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else if let Ok(text) = std::fs::read_to_string(&p) {
                files.push((p.strip_prefix(&from).unwrap().display().to_string(), text));
            }
        }
    }
    repo(name, &files)
}

/// DESK-6. How it looks is checked by a picture.
#[gpui_kit::test]
fn project_comes_first_and_files_are_a_click_away(cx: &mut TestAppContext) {
    let root = shopfront("desk-views");
    let (app, cx) = app(&root, View::Agents, cx);
    cx.simulate_resize(size(px(1440.), px(2000.)));
    // A repo opens on Project, whatever was open before, and without a terminal.
    app.update_in(cx, |app, w, cx| app.open_project(root.clone(), w, cx));
    settle(cx);
    assert_eq!(app.read_with(cx, |app, _| app.view), View::Project);
    assert!(!app.read_with(cx, |app, _| app.dock_shows() || app.terminal_shows));
    // The app's menu has the views and the terminal.
    let labels: Vec<String> = crate::app::menus()
        .into_iter()
        .flat_map(|m| m.items)
        .filter_map(|i| match i {
            gpui_kit::MenuItem::Action { name, .. } => Some(name.to_string()),
            _ => None,
        })
        .collect();
    for name in ["Project", "Board", "Agents", "Terminal", "Add Idea"] {
        assert!(labels.iter().any(|l| l == name), "{name}");
    }

    // CHECKOUT's page has its issues and no other's, and its designs.
    view(&app, cx, View::Board);
    click(cx, "card-CHECKOUT");
    sees(cx, "page-issue intent/features/checkout.md:27");
    no(cx, "page-issue intent/goals/fewer-support-tickets.md:1");
    sees(cx, "design-checkout-totals");
    sees(cx, "design-coupon-field");
    no(cx, "design-signup-google");
    let shows = |app: &App, cx: &mut VisualTestContext, mode: Mode| {
        app.read_with(cx, |app, _| {
            let tab = &app.tabs[app.active];
            assert_eq!(app.view, View::Read);
            assert_eq!(tab.path, "intent/features/checkout.md");
            assert!(tab.mode == mode);
        });
        view(app, cx, View::Board);
        sees(cx, "page-CHECKOUT");
    };
    for (what, mode) in [
        ("page-issue intent/features/checkout.md:27", Mode::Rendered),
        ("panel-file", Mode::Rendered),
        ("panel-source", Mode::Source),
        ("panel-file", Mode::Rendered),
    ] {
        click(cx, what);
        shows(&app, cx, mode);
    }

    // What the menu's Terminal does, as macOS sends it: the terminal shows beside Board.
    click(cx, "view-board");
    cx.simulate_keystrokes("escape");
    settle(cx);
    no(cx, "page-CHECKOUT");
    assert!(!app.read_with(cx, |app, _| app.terminal_shows));
    let mut items = crate::app::menus().into_iter().flat_map(|m| m.items);
    let action = items.find_map(|i| match i {
        gpui_kit::MenuItem::Action { name, action, .. } if name == "Terminal" => Some(action),
        _ => None,
    });
    cx.update(|w, cx| w.dispatch_action(action.unwrap(), cx));
    settle(cx);
    app.read_with(cx, |app, _| {
        assert!(app.terminal_shows && app.dock_tab == crate::app::DockTab::Terminal);
        assert_eq!(app.view, View::Board);
    });
}

/// DESK-7. How it looks is checked by a picture.
#[gpui_kit::test]
fn every_issue_is_listed(cx: &mut TestAppContext) {
    let root = shopfront("desk-issues");
    let text = std::fs::read_to_string(root.join("expected-issues.json")).unwrap();
    let want: serde_json::Value = serde_json::from_str(&text).unwrap();
    let want: Vec<(String, String, u32)> = want["issues"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["ignored"] != true)
        .map(|i| {
            let s = |k: &str| i[k].as_str().unwrap().to_owned();
            (s("code"), s("file"), i["line"].as_u64().unwrap() as u32)
        })
        .collect();
    assert_eq!(want.len(), 9);

    let (app, cx) = app(&root, View::Project, cx);
    cx.simulate_resize(size(px(1440.), px(2000.)));
    settle(cx);
    let row = |(code, file, line): &(String, String, u32)| format!("issue: {code} {file}:{line}");
    for v in [View::Project, View::Board, View::Agents, View::Read] {
        view(&app, cx, v);
        // The count stays at the bottom of every screen.
        let count = at(cx, "status-issues").unwrap();
        assert!(count.bottom() > px(1970.), "{v:?}");
        no(cx, "issue-list");
        click(cx, "status-issues");
        // Beside the screen the owner is on, which stays.
        let list = at(cx, "issue-list").unwrap();
        assert_eq!(app.read_with(cx, |app, _| app.view), v);
        let shown = match v {
            View::Project => Some("graph"),
            View::Board => Some("column-Idea"),
            _ => None,
        };
        if let Some(shown) = shown {
            assert!(at(cx, shown).unwrap().left() < list.left(), "{v:?}");
        }
        sees(cx, "issues: 9");
        // The whole list, also the issues that belong to no feature.
        let rows: BTreeSet<String> = want.iter().map(row).collect();
        assert_eq!(rows.len(), 9);
        for r in &rows {
            let b = at(cx, r).unwrap_or_else(|| panic!("no {r} in {v:?}"));
            assert!(list.contains(&b.center()), "{r}");
        }
        // Pressed again it's gone.
        click(cx, "status-issues");
        no(cx, "issue-list");
    }

    // Each issue opens its place, from the same list, which stays beside it.
    view(&app, cx, View::Board);
    click(cx, "status-issues");
    for issue in &want {
        let b = at(cx, &row(issue)).unwrap();
        // On its message: the buttons are on the line above.
        let p = gpui_kit::point(b.left() + px(40.), b.bottom() - px(12.));
        cx.simulate_click(p, Modifiers::default());
        settle(cx);
        let (_, file, line) = issue;
        app.update(cx, |app, cx| {
            assert_eq!(app.view, View::Read);
            let ix = app.active;
            assert_eq!(app.tabs[ix].path, *file);
            match app.tabs[ix].mode {
                Mode::Source => {
                    let source = app.tabs[ix].source.clone().unwrap();
                    assert_eq!(source.read(cx).cursor_line(cx), *line, "{file}");
                }
                Mode::Rendered => {
                    let doc = app.doc(ix, cx).unwrap();
                    let block = doc.blocks.iter().rposition(|b| b.line <= *line);
                    assert_eq!(app.tabs[ix].current, block, "{file}:{line}");
                }
            }
        });
        sees(cx, "issues: 9");
    }
}

/// LOOK-2: Project, Board, Agents, a feature's page and the top bar have the first Plumb's sizes.
/// The top bar is 36 px, every button in it and on the screens is 24 px, and a field is as high.
/// The count of what needs you is a tag, as high as the buttons (its colours: plumb-ui's button).
#[gpui_kit::test]
fn the_screens_have_the_first_look(cx: &mut TestAppContext) {
    let root = stages("first-look", |_| "G");
    let (app, cx) = app(&root, View::Project, cx);
    let high = |cx: &mut VisualTestContext, what: &str| {
        at(cx, what)
            .unwrap_or_else(|| panic!("no {what} on the screen"))
            .size
            .height
    };
    let button = px(24.);
    for v in [View::Project, View::Board, View::Agents] {
        view(&app, cx, v);
        assert_eq!(high(cx, "top-bar"), px(36.), "{v:?}");
        let bar = at(cx, "top-bar").unwrap();
        for what in [
            "button-view-project",
            "button-view-board",
            "button-view-agents",
            "idea",
            "button-add-idea",
            "button-pause",
            "button-needs",
        ] {
            let b = at(cx, what).unwrap_or_else(|| panic!("no {what}"));
            assert_eq!(b.size.height, button, "{what} on {v:?}");
            // In the middle of the bar, over its 1 px line.
            let room = bar.bottom() - b.bottom() - (b.top() - bar.top());
            assert!(room.abs() <= px(1.), "{what} on {v:?}");
        }
        sees(cx, "needs: 5");
    }

    // Project: its zoom buttons.
    view(&app, cx, View::Project);
    for what in ["button-zoom-out", "button-zoom-in", "button-zoom-fit"] {
        assert_eq!(high(cx, what), button, "{what}");
    }
    // A single sign is a square.
    let sign = at(cx, "button-zoom-in").unwrap();
    assert_eq!(sign.size.width, button);

    // Agents: the choices beside an agent's name are fields as high as a button.
    view(&app, cx, View::Agents);
    click(cx, "agent-builder");
    for what in ["select-Model", "select-Time limit"] {
        assert_eq!(high(cx, what), button, "{what}");
    }

    // A feature's page beside the board, with its close and Source buttons.
    view(&app, cx, View::Board);
    click(cx, "card-TALK");
    sees(cx, "page-TALK");
    for what in ["button-panel-close", "panel-source"] {
        assert_eq!(high(cx, what), button, "{what}");
    }
    assert_eq!(high(cx, "top-bar"), px(36.));
}
