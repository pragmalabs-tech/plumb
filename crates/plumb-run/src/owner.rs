//! What the owner does: start, stop and answer. Each refuses in plain words when it can't.

use std::path::Path;
use std::process::{Child, Command, Stdio};

use plumb_core::Workspace;
use plumb_core::model::{Code, NodeData, Stage};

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
    let runs = store.all();
    if let Some(r) = runs.iter().find(|r| store.is_live(r)) {
        return Err(format!(
            "{} is being built. One at a time: wait for it, or use `plumb stop {}`.",
            r.feature, r.feature
        ));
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
    let (id, title) = match chosen {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&new);
            return Err(e);
        }
    };
    let mut run = Run {
        n: 1 + store.all().iter().filter(|r| r.feature == id).count() as u32,
        feature: id,
        title,
        phase: Phase::Build,
        state: State::Working,
        step: "Starting".into(),
        base: git::sha(&new, "HEAD")?,
        started: now(),
        worked: 0,
        since: None,
        heard: now(),
        limit_from: 0,
        session: None,
        tell: Vec::new(),
        tries: Vec::new(),
    };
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

/// The worker ended in the middle of its work: a crash, or a restart of the Mac.
fn broke_off(r: &Run) -> bool {
    matches!(r.state, State::Working | State::Paused { .. })
}

fn choose(
    store: &Store,
    copy: &Path,
    feature: Option<&str>,
    main: &str,
) -> Result<(String, String), String> {
    let ws = Workspace::open(copy).map_err(|e| e.to_string())?;
    let g = ws.graph();
    if let Some(i) = g.issues.iter().find(|i| i.code == Code::BadAgent) {
        return Err(format!("{}:{}: {}", i.file, i.pos.line, i.message));
    }
    let next = plumb_core::stage::next(g);
    let Some(id) = feature else {
        // One that has begun and waits for the owner isn't begun again.
        let first = next.ready.iter().find(|r| store.of(&r.id).is_none());
        return first
            .map(|r| (r.id.to_string(), r.title.clone()))
            .ok_or_else(|| {
                format!("Nothing is ready to build, as {main} is committed. `plumb next` says why.")
            });
    };
    let node = g.node(id).ok_or(format!("{main} has no feature {id}"))?;
    let NodeData::Feature(f) = &node.data else {
        return Err(format!("{id} isn't a feature"));
    };
    if f.stage == Stage::Ready {
        return Ok((id.to_owned(), node.title.clone().unwrap_or_default()));
    }
    let mut why = format!(
        "{id} isn't ready to build. As {main} is committed, it's in {}.",
        f.stage.as_str()
    );
    for w in &f.waits_for {
        why += &format!("\n  {}: {}", w.id, w.why);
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
                "{id} failed its checks twice, so it waits for you. `plumb runs` shows both results."
            ));
        }
        State::Waiting => return Err(format!("{id} is built and waits for you.")),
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
fn send(store: &Store, run: &mut Run, plumb: &Path) -> Result<Child, String> {
    use std::os::unix::process::CommandExt;
    run.state = State::Working;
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

/// Ends a run and everything it started, and keeps its branch (RUN-4).
pub fn stop(store: &Store, feature: Option<&str>) -> Result<Run, String> {
    let _lock = store.lock()?;
    let run = match feature {
        Some(f) => store.of(f).ok_or(format!("{f} has no run"))?,
        None => store
            .all()
            .into_iter()
            .rev()
            .find(|r| store.is_live(r))
            .ok_or("nothing is running")?,
    };
    if !store.is_live(&run) && !broke_off(&run) {
        return Err(format!("{} isn't running", run.feature));
    }
    proc::end(&mut store.processes(&run));
    // Read again: the worker may have written while it was being stopped.
    let mut run = store.load(&run.name())?;
    if !broke_off(&run) {
        return Err(format!("{} had just finished its work", run.feature));
    }
    let worked = run.since.map_or(0, |s| run.heard.saturating_sub(s));
    run.rest(State::Stopped, worked);
    git::publish(&store.repo, &store.copy(&run.feature), &run.branch())?;
    store.save(&run)?;
    Ok(run)
}

/// Writes the owner's answer into the spec on `main`, then lets the build go on from there
/// (RUN-5).
pub fn answer(store: &Store, feature: &str, words: &str, plumb: &Path) -> Result<Started, String> {
    let _lock = store.lock()?;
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
