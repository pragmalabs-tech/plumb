//! What the owner does: start, stop and answer. Each refuses in plain words when it can't.

use std::path::Path;
use std::process::{Child, Command, Stdio};

use plumb_core::Workspace;
use plumb_core::model::{Code, NodeData, Stage};

use crate::check::Checked;
use crate::store::{Phase, Run, State, Store, now};
use crate::{git, proc, prompt};

pub struct Started {
    pub run: Run,
    /// The worker. It goes on if this process ends.
    pub worker: Child,
    /// Set when this goes on with a run that had begun before.
    pub again: bool,
}

/// Starts the feature named, or the first one ready (RUN-1). A run that broke off or was
/// stopped goes on from where it was (RUN-6). `plumb` is the program to run the worker with.
pub fn start(store: &Store, feature: Option<&str>, plumb: &Path) -> Result<Started, String> {
    let _lock = store.lock()?;
    store.may_start()?;
    let runs = store.all();
    if let Some(r) = runs.iter().find(|r| store.is_live(r)) {
        return Err(format!(
            "{} is being built. One at a time: wait for it, or use `plumb stop {}`.",
            r.feature, r.feature
        ));
    }
    // While the Master looks nothing is begun, so a look that ended early starts over, from
    // `main` as it is now.
    for r in &runs {
        if !r.is_begun() && !matches!(r.state, State::Held { .. }) {
            proc::end(&mut store.processes(r));
            let _ = std::fs::remove_dir_all(store.dir(r));
        }
    }
    let begun = match feature {
        Some(f) => store.of(f),
        None => runs.into_iter().rev().find(broke_off),
    };
    if let Some(run) = begun {
        return go_on(store, run, plumb);
    }

    // Chosen from a new copy, so what isn't committed on `main` is never counted as agreed.
    let main = git::main_branch(&store.repo)?;
    let new = store.copy(".new");
    let _ = std::fs::remove_dir_all(&new);
    git::copy(&store.repo, main, &new)?;
    let chosen = choose(store, &new, feature, main);
    let mut run = match chosen {
        Ok(r) => r,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&new);
            return Err(e);
        }
    };
    run.base = git::sha(&new, "HEAD")?;
    run.named = feature.is_some();
    git::text(&new, &["checkout", "-q", "-b", &run.branch()])?;
    let copy = store.copy(&run.feature);
    let _ = std::fs::remove_dir_all(&copy);
    std::fs::rename(&new, &copy).map_err(|e| format!("{}: {e}", copy.display()))?;
    let worker = send(store, &mut run, plumb)?;
    Ok(Started {
        run,
        worker,
        again: false,
    })
}

/// A run that is about to start.
pub(crate) fn first_run(
    store: &Store,
    feature: String,
    title: String,
    base: String,
    phase: Phase,
) -> Run {
    Run {
        n: 1 + store.all().iter().filter(|r| r.feature == feature).count() as u32,
        feature,
        title,
        named: false,
        phase,
        state: State::Working,
        step: "Starting".into(),
        base,
        started: now(),
        worked: 0,
        since: None,
        heard: now(),
        limit_from: 0,
        session: None,
        tell: Vec::new(),
        tries: Vec::new(),
        words: Vec::new(),
        checked: String::new(),
        by_pause: false,
    }
}

/// The worker ended in the middle of its work: a crash, or a restart of the Mac.
pub(crate) fn broke_off(r: &Run) -> bool {
    r.is_open() && r.is_going()
}

fn choose(store: &Store, copy: &Path, feature: Option<&str>, main: &str) -> Result<Run, String> {
    let ws = Workspace::open(copy).map_err(|e| e.to_string())?;
    let mut g = ws.graph().clone();
    store.overlay_due(&mut g, &store.all())?;
    let g = &g;
    if let Some(i) = g.issues.iter().find(|i| i.code == Code::BadAgent) {
        return Err(format!("{}:{}: {}", i.file, i.pos.line, i.message));
    }
    let next = plumb_core::stage::next(g);
    // The Master looks first, unless the owner lifted the hold on this one and it has no other
    // hold to look at again.
    let holds = store.holds()?;
    let again = |id: &str| holds.get(id).is_some_and(|h| !h.lifted);
    let again = next.ready.iter().any(|r| again(&r.id));
    let begins = |id: String, title: String| {
        let lifted = holds.get(&id).is_some_and(|h| h.lifted);
        let phase = if lifted && !again {
            Phase::Build
        } else {
            Phase::Master
        };
        first_run(store, id, title, String::new(), phase)
    };
    let Some(id) = feature else {
        return next
            .ready
            .first()
            .map(|r| begins(r.id.to_string(), r.title.clone()))
            .ok_or_else(|| {
                format!("Nothing is ready to build, as {main} is committed. `plumb next` says why.")
            });
    };
    let node = g.node(id).ok_or(format!("{main} has no feature {id}"))?;
    let NodeData::Feature(f) = &node.data else {
        return Err(format!("{id} isn't a feature"));
    };
    if f.stage == Stage::Ready {
        return Ok(begins(
            id.to_owned(),
            node.title.clone().unwrap_or_default(),
        ));
    }
    let mut why = format!(
        "{id} isn't ready to build. As {main} is committed, it's in {}.",
        f.stage.as_str()
    );
    for w in &f.waits_for {
        why += &format!("\n  {}: {}", w.id, w.why);
        if &*w.id == plumb_core::stage::MASTER {
            why += &format!("\n`plumb lift {id}` lifts the hold.");
        }
    }
    Err(why)
}

fn go_on(store: &Store, mut run: Run, plumb: &Path) -> Result<Started, String> {
    let id = run.feature.clone();
    let said = match &run.state {
        State::Asks(q) => {
            return Err(format!(
                "{id} waits for your answer: {}\nUse `plumb answer {id} \"…\"`.",
                q.question
            ));
        }
        State::Failed => {
            return Err(format!(
                "{id} failed its checks twice, so it waits for you. `plumb runs` shows both results; `plumb send-back {id} \"…\"` says what to do."
            ));
        }
        State::Waiting => {
            return Err(format!(
                "{id} is built and waits for you. `plumb accept {id}` shows it."
            ));
        }
        State::Merged { .. } => return Err(format!("{id} is accepted.")),
        State::Held { why, .. } => return Err(format!("The Master holds {id}: {why}")),
        State::Stopped if run.by_pause => "The owner paused everything, and now it goes on.",
        State::Stopped => "The owner stopped you, and now wants you to go on.",
        State::TimeUp => "Your time ran out. The owner has given you the same time again.",
        State::Broke { .. } | State::Working | State::Paused { .. } => {
            "You were cut off in the middle of your work."
        }
        // What to put back is already in `tell`.
        State::Refused { .. } => "",
    };
    if !said.is_empty() && run.phase == Phase::Build {
        run.tell.push(said.to_owned());
    }
    // A crash can leave the agent running with nobody listening.
    proc::end(&mut store.processes(&run));
    if let Some(s) = run.since {
        run.rest(State::Working, run.heard.saturating_sub(s));
    }
    run.limit_from = run.worked;
    let worker = send(store, &mut run, plumb)?;
    Ok(Started {
        run,
        worker,
        again: true,
    })
}

/// Starts the worker, apart from this terminal, and writes down which process it is before
/// anything else can ask.
pub(crate) fn send(store: &Store, run: &mut Run, plumb: &Path) -> Result<Child, String> {
    use std::os::unix::process::CommandExt;
    run.state = State::Working;
    run.by_pause = false;
    store.save(run)?;
    let dir = store.dir(run);
    let io = |e: std::io::Error| format!("the worker can't start: {e}");
    let log = std::fs::File::create(dir.join("worker.log")).map_err(io)?;
    let child = Command::new(plumb)
        .arg("run-worker")
        .arg(run.name())
        .arg(&store.repo)
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(io)?)
        .stderr(log)
        .process_group(0)
        .spawn()
        .map_err(io)?;
    let seen = proc::started(child.id()).map(|s| (child.id(), s));
    proc::save(&dir.join("worker"), &seen.into_iter().collect());
    Ok(child)
}

/// Ends a run and everything it started, and keeps its branch (RUN-4). The Shaper's work on an
/// idea or a feature ends the same way, and the talk is kept.
pub fn stop(store: &Store, feature: Option<&str>) -> Result<Run, String> {
    let _lock = store.lock()?;
    let talk = feature.and_then(|f| crate::shape::talk(store, f));
    if let Some((run, _)) = talk.filter(|(r, _)| r.is_going()) {
        proc::end(&mut store.processes(&run));
        let mut run = store.load(&run.name())?;
        if !run.is_going() {
            return Err("the Shaper had just finished its work".into());
        }
        let worked = run.since.map_or(0, |s| run.heard.saturating_sub(s));
        run.rest(State::Stopped, worked);
        store.save(&run)?;
        return Ok(run);
    }
    let run = match feature {
        Some(f) => store.last(f).ok_or(format!("{f} has no run"))?,
        None => store
            .all()
            .into_iter()
            .rev()
            .find(|r| store.is_live(r))
            .ok_or("nothing is running")?,
    };
    if !store.is_live(&run) && !run.is_going() {
        return Err(format!("{} isn't running", run.feature));
    }
    proc::end(&mut store.processes(&run));
    // Read again: the worker may have written while it was being stopped.
    let mut run = store.load(&run.name())?;
    if !run.is_going() {
        return Err(format!("{} had just finished its work", run.feature));
    }
    let worked = run.since.map_or(0, |s| run.heard.saturating_sub(s));
    run.rest(State::Stopped, worked);
    if run.is_begun() {
        git::publish(&store.repo, &store.copy(&run.feature), &run.branch())?;
    }
    store.save(&run)?;
    Ok(run)
}

/// Lifts the Master's hold on a feature, and gives the reason it had (MASTER-1).
pub fn lift(store: &Store, feature: &str) -> Result<String, String> {
    let _lock = store.lock()?;
    let mut holds = store.holds()?;
    let Some(h) = holds.get_mut(feature).filter(|h| !h.lifted) else {
        return Err(format!("the Master doesn't hold {feature}"));
    };
    h.lifted = true;
    let why = h.why.clone();
    store.save_holds(&holds)?;
    Ok(why)
}

/// Writes the owner's answer into the spec on `main`, then lets the build go on from there
/// (RUN-5).
pub fn answer(store: &Store, feature: &str, words: &str, plumb: &Path) -> Result<Started, String> {
    let _lock = store.lock()?;
    store.may_start()?;
    let mut run = store.of(feature).ok_or(format!("{feature} has no run"))?;
    let State::Asks(q) = run.state.clone() else {
        return Err(format!("{feature} has no question for you"));
    };
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.is_empty() {
        return Err("the answer is empty".into());
    }
    let main = git::main_branch(&store.repo)?;
    on_main(store, main)?;
    let ws = Workspace::open(&store.repo).map_err(|e| e.to_string())?;
    let open = prompt::specs(&ws, feature);
    let (spec, _) = open
        .iter()
        .find(|(n, _)| *n.id == *q.spec)
        .or(open.first())
        .ok_or(format!("{feature} has no spec left to build"))?;
    let (file, id) = (spec.file.to_string(), spec.id.to_string());
    if !git::text(&store.repo, &["status", "--porcelain", "--", &file])?.is_empty() {
        return Err(format!(
            "{file} has changes that aren't committed. Commit or undo them first, because the answer is committed there."
        ));
    }

    let before = ws.text(&file).unwrap_or("").to_owned();
    let end = spec.span.map_or(before.len(), |s| s.range().end);
    let end = before.get(..end).map_or(end, |t| t.trim_end().len());
    let asked = q.question.split_whitespace().collect::<Vec<_>>().join(" ");
    let line = format!("\n  - Answer: {words} (asked: {asked})");
    let after = plumb_core::patch::replace(&before, end..end, &line).ok_or("the spec moved")?;
    let errors = ws.graph().error_count();
    let mut with = ws;
    with.update(&file, Some(after.clone()));
    if with.graph().error_count() > errors {
        let new = with.graph().issues.iter().find(|i| *i.file == *file);
        let why = new.map_or("", |i| &i.message);
        return Err(format!("the answer would break the spec: {why}"));
    }
    let path = store.repo.join(&file);
    std::fs::write(&path, after).map_err(|e| format!("{}: {e}", path.display()))?;
    let subject = format!("Answer a question about {id}");
    git::text(
        &store.repo,
        &["commit", "-q", "-m", &subject, "--only", "--", &file],
    )?;

    run.base = git::take_main(&store.repo, &store.copy(feature), main)?;
    run.tell = vec![format!(
        "You asked about {id}: {asked}\n\nThe owner answered: {words}\n\nThe answer is in the spec now, and in your branch."
    )];
    run.limit_from = run.worked;
    let worker = send(store, &mut run, plumb)?;
    Ok(Started {
        run,
        worker,
        again: true,
    })
}

/// What the owner sees before accepting: each spec as they agreed it, with its result.
#[derive(Debug, Clone, PartialEq)]
pub struct Proven {
    pub run: Run,
    /// Each spec's text as written, beside its result.
    pub specs: Vec<(String, Checked)>,
    /// Commits on `main` that weren't there when it was checked.
    pub since: usize,
}

/// A feature in Accept, or why it can't be accepted (ACCEPT-1).
pub fn proven(store: &Store, feature: &str) -> Result<Proven, String> {
    let run = store.of(feature).ok_or(format!("{feature} has no run"))?;
    if run.state != State::Waiting {
        return Err(format!(
            "{feature} isn't proven yet, so it can't be accepted. `plumb runs` shows where it is."
        ));
    }
    let main = git::main_branch(&store.repo)?;
    on_main(store, main)?;
    let copy = store.copy(feature);
    if git::sha(&copy, "HEAD")? != run.checked {
        return Err(format!(
            "{feature} has changed since it was checked. Use `plumb send-back {feature} \"…\"` to have it checked again."
        ));
    }
    let base = git::workspace_at(&copy, &run.base)?;
    let texts = prompt::specs(&base, feature);
    let results = run.tries.last().cloned().unwrap_or_default();
    let specs = results
        .into_iter()
        .map(|r| {
            let text = texts.iter().find(|(n, _)| *n.id == *r.spec);
            (text.map_or_else(String::new, |(_, t)| (*t).to_owned()), r)
        })
        .collect();
    let since = format!("{}..{main}", run.base);
    let since = git::text(&store.repo, &["rev-list", "--count", &since])?;
    Ok(Proven {
        since: since.parse().unwrap_or(0),
        run,
        specs,
    })
}

/// The change itself, as `git diff main...plumb/ID` gives it.
pub fn change(store: &Store, run: &Run) -> Result<String, String> {
    let main = git::main_branch(&store.repo)?;
    let range = format!("{main}...{}", run.branch());
    git::text(
        &store.repo,
        &["diff", "--no-color", "--no-ext-diff", &range],
    )
}

/// Merges the branch into `main` on this Mac, then records each spec as built by that merge
/// (ACCEPT-1). Nothing is pushed.
pub fn accept(store: &Store, feature: &str) -> Result<Run, String> {
    let _lock = store.lock()?;
    let Proven { mut run, specs, .. } = proven(store, feature)?;
    let repo = &store.repo;
    let copy = store.copy(feature);
    git::publish(repo, &copy, &run.branch())?;

    // Refused before anything changes, with the files named: git's own refusal comes halfway.
    let fork = git::text(repo, &["merge-base", "HEAD", &run.checked])?;
    let touched = git::text(repo, &["diff", "--name-only", &fork, &run.checked])?;
    let ledger = ledger(repo)?;
    let mine = git::changed(repo)?;
    let both: Vec<&str> = mine
        .iter()
        .map(String::as_str)
        .filter(|f| *f == ledger || touched.lines().any(|t| t == *f))
        .collect();
    if !both.is_empty() {
        return Err(format!(
            "commit or undo your changes first, because accepting changes the same files:\n  {}",
            both.join("\n  ")
        ));
    }

    let ids: Vec<&str> = specs.iter().map(|(_, r)| r.spec.as_str()).collect();
    let trailers: String = ids.iter().map(|i| format!("Spec: {i}\n")).collect();
    let message = format!("Accept {feature}: {}\n\n{trailers}", run.title);
    let merge = ["merge", "-q", "--no-ff", "-m", &message, &run.checked];
    if let Err(e) = git::text(repo, &merge) {
        let _ = git::text(repo, &["merge", "--abort"]);
        return Err(format!(
            "it doesn't fit with what is on main now, so nothing was merged:\n{e}"
        ));
    }
    let commit = git::text(repo, &["rev-parse", "--short=7", "HEAD"])?;
    run.state = State::Merged {
        commit: commit.clone(),
    };
    // Saved before the ledger: from here on it's merged, whatever happens next.
    store.save(&run)?;
    // What was said about this version of the feature doesn't count for a later one.
    // A failure here must not keep the merge out of the ledger.
    if let Ok(mut holds) = store.holds()
        && holds.remove(feature).is_some()
    {
        let _ = store.save_holds(&holds);
    }

    let day = git::text(repo, &["show", "-s", "--format=%cs", "HEAD"])?;
    let rows: String = ids
        .iter()
        .map(|i| format!("| {i} | built | {day} | commit {commit} |\n"))
        .collect();
    let path = repo.join(&ledger);
    let io = |e: std::io::Error| format!("{feature} is merged as {commit}, but {ledger}: {e}");
    let before = std::fs::read_to_string(&path).map_err(io)?;
    std::fs::write(&path, add_rows(&before, &rows)).map_err(io)?;
    let subject = format!("Record {} as built", ids.join(", "));
    git::text(
        repo,
        &["commit", "-q", "-m", &subject, "--only", "--", &ledger],
    )?;

    let _ = std::fs::remove_dir_all(&copy);
    let _ = git::text(repo, &["branch", "-q", "-D", &run.branch()]);
    Ok(run)
}

pub(crate) fn ledger(repo: &Path) -> Result<String, String> {
    let ws = Workspace::open(repo).map_err(|e| e.to_string())?;
    Ok(format!("{}/_foundation/status.md", ws.config().root))
}

/// New rows go after the last row of the ledger's table, which can have text below it.
pub(crate) fn add_rows(text: &str, rows: &str) -> String {
    let mut end = 0;
    let mut at = 0;
    for l in text.split_inclusive('\n') {
        at += l.len();
        if l.trim_start().starts_with('|') {
            end = at;
        }
    }
    let (table, rest) = text.split_at(end);
    let gap = if table.is_empty() || table.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    format!("{table}{gap}{rows}{rest}")
}

/// Gives the feature back to the Builder with the owner's words, exactly as typed (ACCEPT-2).
/// The checks start over: the owner has had a say, so it may fail once more.
pub fn send_back(
    store: &Store,
    feature: &str,
    words: &str,
    plumb: &Path,
) -> Result<Started, String> {
    let _lock = store.lock()?;
    store.may_start()?;
    let mut run = store.of(feature).ok_or(format!("{feature} has no run"))?;
    if store.is_live(&run) {
        return Err(format!(
            "{feature} is being worked on. `plumb stop {feature}` first, or wait."
        ));
    }
    if words.trim().is_empty() {
        return Err("say what should be different".into());
    }
    if let State::Asks(q) = &run.state {
        return Err(format!(
            "{feature} waits for your answer: {}\nUse `plumb answer {feature} \"…\"`.",
            q.question
        ));
    }
    if let Some(last) = run.tries.last() {
        let why = prompt::failures(last);
        if !why.is_empty() {
            run.tell.push(format!("These were not proven:\n\n{why}"));
        }
    }
    proc::end(&mut store.processes(&run));
    run.words.push(words.to_owned());
    run.tries.clear();
    run.phase = Phase::Build;
    run.since = None;
    run.limit_from = run.worked;
    let main = git::main_branch(&store.repo)?;
    run.base = git::take_main(&store.repo, &store.copy(feature), main)?;
    let worker = send(store, &mut run, plumb)?;
    Ok(Started {
        run,
        worker,
        again: true,
    })
}

/// What is committed or merged goes to `main`, so it has to be the branch that is checked out.
pub(crate) fn on_main(store: &Store, main: &str) -> Result<(), String> {
    let at = git::text(&store.repo, &["branch", "--show-current"])?;
    if at == main {
        Ok(())
    } else {
        Err(format!(
            "switch to {main} first; this goes there, and you're on {at}"
        ))
    }
}
