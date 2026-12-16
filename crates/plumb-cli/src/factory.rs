//! The factory's commands: run, runs, stop, answer, accept and lift
//! (intent/features/run.md).

use std::io::Write;
use std::path::Path;
use std::time::Duration;

use plumb_core::model::NodeData;
use plumb_core::{Graph, Workspace};
use plumb_run::check::{Checked, Outcome};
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

/// Shows each spec with its proof, then merges if the owner says yes (ACCEPT-1).
pub fn accept(out: &mut dyn Write, feature: &str, path: &Path, yes: bool) -> Result<bool, String> {
    let store = Store::open(path)?;
    let p = plumb_run::proven(&store, feature)?;
    line(out, &format!("{feature}  {}\n", p.run.title))?;
    for (text, r) in &p.specs {
        line(out, text)?;
        for k in &r.proofs {
            let shows = k.shows.replace('\n', "\n      ");
            line(out, &format!("    {}: {}", k.outcome.as_str(), k.check))?;
            if k.outcome != Outcome::Person {
                line(out, &format!("      {shows}"))?;
            }
        }
        if let Some((_, why)) = &r.judged {
            line(out, &format!("    the Validator: {why}"))?;
        }
        line(out, "")?;
    }
    let branch = p.run.branch();
    line(out, &format!("The change itself: git diff main...{branch}"))?;
    let hand = p
        .specs
        .iter()
        .filter(|(_, r)| r.outcome() == Outcome::Person);
    let hand: Vec<&str> = hand.map(|(_, r)| r.spec.as_str()).collect();
    if !hand.is_empty() {
        line(out, &format!("Only you can check {}.", hand.join(", ")))?;
    }
    if p.since > 0 {
        let n = p.since;
        let s = if n == 1 { "" } else { "s" };
        line(
            out,
            &format!("main has {n} newer commit{s} than it was checked with."),
        )?;
    }
    if !yes {
        write!(out, "Merge it into main? Nothing is pushed. [y/N] ")
            .and_then(|()| out.flush())
            .map_err(|e| e.to_string())?;
        let mut said = String::new();
        std::io::stdin()
            .read_line(&mut said)
            .map_err(|e| e.to_string())?;
        if !matches!(said.trim().to_lowercase().as_str(), "y" | "yes") {
            line(
                out,
                &format!(
                    "Not merged. `plumb send-back {feature} \"…\"` says what should be different."
                ),
            )?;
            return Ok(false);
        }
    }
    let run = plumb_run::accept(&store, feature)?;
    say(out, &run, &store)?;
    Ok(true)
}

pub fn send_back(
    out: &mut dyn Write,
    feature: &str,
    words: &str,
    path: &Path,
) -> Result<bool, String> {
    let store = Store::open(path)?;
    let started = plumb_run::send_back(&store, feature, words, &me()?)?;
    watch(out, &store, started)
}

pub fn stop(out: &mut dyn Write, feature: Option<&str>, path: &Path) -> Result<(), String> {
    let store = Store::open(path)?;
    let run = plumb_run::stop(&store, feature)?;
    say(out, &run, &store)
}

/// Lifts the Master's hold (MASTER-1). It starts nothing.
pub fn lift(out: &mut dyn Write, feature: &str, path: &Path) -> Result<(), String> {
    let why = plumb_run::lift(&Store::open(path)?, feature)?;
    line(
        out,
        &format!(
            "{feature} is no longer held. The Master's reason was: {why}\n`plumb next` shows its place."
        ),
    )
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
        if let State::Held {
            then: Some(then), ..
        } = &run.state
        {
            say(out, &run, store)?;
            s.run = store.load(then)?;
            line(out, &format!("{} starts: {}", s.run.feature, s.run.title))?;
            continue;
        }
        if run.step != last && !ended {
            line(out, &format!("  {}", run.step))?;
            last.clone_from(&run.step);
        }
        if ended {
            // `plumb stop` holds the lock until it has written how the run ended.
            let _lock = store.lock()?;
            let run = store.load(&s.run.name())?;
            if matches!(run.state, State::Held { then: Some(_), .. }) {
                continue;
            }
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
        State::Stopped if !r.is_begun() => (
            "Stopped while the Master looked".into(),
            format!("Nothing was begun. `plumb run {id}` starts over."),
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
        State::Failed => (
            "Failed its checks twice, waits for you".into(),
            r.tries
                .iter()
                .enumerate()
                .map(|(i, t)| format!("Try {}\n{}", i + 1, plumb_run::failures(t)))
                .chain([format!(
                    "`plumb send-back {id} \"…\"` gives it back with your words."
                )])
                .collect(),
        ),
        State::Broke { why } => (
            "Broke".into(),
            format!("{why}\n`plumb run {id}` tries again."),
        ),
        State::Waiting => (
            "Built, waits for you".into(),
            format!(
                "{}`plumb accept {id}` shows the proof and merges it; `plumb send-back {id} \"…\"` says what should be different.",
                r.tries.last().map(|t| results(t)).unwrap_or_default()
            ),
        ),
        State::Held { why, .. } => (
            "Held by the Master".into(),
            match store.holds()?.get(id) {
                Some(h) if !h.lifted => format!("{why}\n`plumb lift {id}` lifts the hold."),
                _ => format!("{why}\nThe hold was lifted."),
            },
        ),
        State::Merged { commit } => (format!("Accepted as {commit}"), String::new()),
    };
    line(out, &format!("{id}  {is} · {}", time(r.seconds())))?;
    for l in then.lines() {
        line(out, &format!("  {l}"))?;
    }
    Ok(())
}

/// Each spec with its result on a line, and the proof of what failed.
fn results(all: &[Checked]) -> String {
    let wide = all.iter().map(|r| r.spec.len()).max().unwrap_or(0);
    all.iter()
        .map(|r| format!("{:wide$}  {}\n", r.spec, r.outcome().as_str()))
        .collect()
}

/// `plumb check`: true when nothing failed (VERIFY-1).
pub fn check(out: &mut dyn Write, id: Option<&str>, path: &Path) -> Result<bool, String> {
    let ws = Workspace::open(path).map_err(|e| e.to_string())?;
    let g = ws.graph();
    if let Some(id) = id {
        g.node(id)
            .filter(|n| matches!(n.data, NodeData::Feature(_) | NodeData::Spec(_)))
            .ok_or(format!("no spec or feature {id}"))?;
    }
    let mut specs = Vec::new();
    let mut without = 0;
    for n in &g.nodes {
        let NodeData::Spec(s) = &n.data else {
            continue;
        };
        if s.retired || id.is_some_and(|i| *n.id != *i && *s.feature != *i) {
            continue;
        }
        if s.checks.is_empty() {
            without += 1;
        } else {
            specs.push((n.id.to_string(), s.checks.clone()));
        }
    }
    let how = &ws.config().checks;
    let pictures = std::env::temp_dir().join("plumb-pictures");
    let all =
        plumb_run::check::run(path, how, &pictures, &specs, None, &mut |_| {})?.unwrap_or_default();
    let wide = all.iter().map(|r| r.spec.len()).max().unwrap_or(0);
    for r in &all {
        line(out, &format!("{:wide$}  {}", r.spec, r.outcome().as_str()))?;
        for p in &r.proofs {
            let shows = p.shows.replace('\n', "\n      ");
            line(out, &format!("    {}\n      {shows}", p.check))?;
        }
    }
    let failed = all.iter().filter(|r| r.outcome().failed()).count();
    line(out, &format!("\n{} checked, {failed} failed", all.len()))?;
    if without > 0 {
        line(out, &format!("{without} name no check"))?;
    }
    Ok(failed == 0)
}

/// The graph with the Master's holds (MASTER-1) and the stage of every open run in it
/// (VERIFY-4). A folder that isn't the top of a git repo has neither.
pub fn with_runs(g: &Graph, path: &Path) -> Result<Graph, String> {
    let mut g = g.clone();
    if let Ok(store) = Store::open(path) {
        store.overlay(&mut g)?;
    }
    Ok(g)
}

fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Master => "The Master looks",
        Phase::Build => "Building",
        Phase::Check => "Checking",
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
