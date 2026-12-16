//! The factory's commands: run, runs, stop and answer (intent/features/run.md).

use std::io::Write;
use std::path::Path;
use std::time::Duration;

use plumb_run::store::now;
use plumb_run::{Phase, Run, Started, State, Store};

fn me() -> Result<std::path::PathBuf, String> {
    std::env::current_exe().map_err(|e| e.to_string())
}

pub fn run(out: &mut dyn Write, feature: Option<&str>, path: &Path) -> Result<bool, String> {
    let store = Store::open(path)?;
    let started = plumb_run::start(&store, feature, &me()?)?;
    watch(out, &store, started)
}

pub fn answer(
    out: &mut dyn Write,
    feature: &str,
    words: &str,
    path: &Path,
) -> Result<bool, String> {
    let store = Store::open(path)?;
    let started = plumb_run::answer(&store, feature, words, &me()?)?;
    watch(out, &store, started)
}

pub fn stop(out: &mut dyn Write, feature: Option<&str>, path: &Path) -> Result<(), String> {
    let store = Store::open(path)?;
    let run = plumb_run::stop(&store, feature)?;
    say(out, &run, &store)
}

pub fn runs(out: &mut dyn Write, path: &Path) -> Result<(), String> {
    let store = Store::open(path)?;
    let runs = store.all();
    if runs.is_empty() {
        return line(
            out,
            "No runs yet. `plumb run` starts the first feature that is ready.",
        );
    }
    for r in runs.iter().rev() {
        say(out, r, &store)?;
    }
    Ok(())
}

/// Shows each step until the owner is needed. Closing this doesn't end the build.
fn watch(out: &mut dyn Write, store: &Store, mut s: Started) -> Result<bool, String> {
    let (id, how) = (&s.run.feature, if s.again { "goes on" } else { "starts" });
    line(out, &format!("{id} {how}: {}", s.run.title))?;
    line(
        out,
        &format!("You can close this. `plumb runs` shows it, `plumb stop {id}` ends it."),
    )?;
    let mut last = String::new();
    loop {
        let ended = s.worker.try_wait().map_err(|e| e.to_string())?.is_some();
        let run = store.load(&s.run.name())?;
        if run.step != last && !ended {
            line(out, &format!("  {}", run.step))?;
            last.clone_from(&run.step);
        }
        if ended {
            // `plumb stop` holds the lock until it has written how the run ended.
            let _lock = store.lock()?;
            let run = store.load(&s.run.name())?;
            say(out, &run, store)?;
            return Ok(run.state == State::Waiting);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// A run in one line, and what the owner can do about it below.
fn say(out: &mut dyn Write, r: &Run, store: &Store) -> Result<(), String> {
    let id = &r.feature;
    let live = store.is_live(r);
    let (is, then) = match &r.state {
        State::Working if live => (format!("{} · {}", doing(r.phase), r.step), String::new()),
        State::Paused { until } if live => (
            format!(
                "Paused by the usage limit, goes on in {}",
                time(until.saturating_sub(now()))
            ),
            String::new(),
        ),
        State::Working | State::Paused { .. } => (
            "Broke off".into(),
            format!("`plumb run {id}` goes on from where it was."),
        ),
        State::Asks(q) => (
            "Asks you".into(),
            format!(
                "{}\nSuggested: {}\n`plumb answer {id} \"…\"` goes on.",
                q.question, q.suggestion
            ),
        ),
        State::Stopped => (
            "Stopped".into(),
            format!(
                "The branch {} is kept. `plumb run {id}` goes on.",
                r.branch()
            ),
        ),
        State::TimeUp => (
            "Stopped at its time limit".into(),
            format!("`plumb run {id}` gives it the same time again."),
        ),
        State::Refused { why } => (
            "Refused: it changes what you agreed".into(),
            format!("{why}\n`plumb run {id}` sends it back to be put right."),
        ),
        State::Broke { why } => (
            "Broke".into(),
            format!("{why}\n`plumb run {id}` tries again."),
        ),
        State::Waiting => (
            "Built, waits for you".into(),
            format!("It's on the branch {}.", r.branch()),
        ),
    };
    line(out, &format!("{id}  {is} · {}", time(r.seconds())))?;
    for l in then.lines() {
        line(out, &format!("  {l}"))?;
    }
    Ok(())
}

fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Build => "Building",
        Phase::Accept => "Accept",
    }
}

fn time(s: u64) -> String {
    match s {
        0..60 => format!("{s} s"),
        60..3600 => format!("{} min", s / 60),
        _ => format!("{} h {:02} min", s / 3600, s % 3600 / 60),
    }
}

/// A closed pipe ends the watching quietly, never the build.
fn line(out: &mut dyn Write, s: &str) -> Result<(), String> {
    writeln!(out, "{s}")
        .and_then(|()| out.flush())
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::BrokenPipe => String::new(),
            _ => e.to_string(),
        })
}
