//! DESK: what starts by itself and what is paused, for one repo. The owner's two switches are
//! kept beside the runs, so the app, the command line and a worker that is on its own all go by
//! them.

use std::path::Path;

use plumb_core::Graph;
use serde::{Deserialize, Serialize};

use crate::owner::{Started, broke_off, start, stop};
use crate::shape;
use crate::store::{Run, State, Store, now, write};

const FILE: &str = "desk.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Desk {
    /// The next ready feature starts by itself while Plumb is open (DESK-3).
    pub next: bool,
    /// Nothing new starts (DESK-4).
    pub paused: bool,
    /// When the owner last turned either of them on again. What ended before that is behind them.
    pub from: u64,
}

impl Store {
    /// One that can't be read is an error, never "not paused".
    pub fn desk(&self) -> Result<Desk, String> {
        let p = self.folder().join(FILE);
        let text = match std::fs::read_to_string(&p) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Desk::default()),
            t => t.map_err(|e| format!("{}: {e}", p.display()))?,
        };
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))
    }

    fn save_desk(&self, d: &Desk) -> Result<(), String> {
        write(self.folder(), FILE, d)
    }

    /// Refuses while everything is paused.
    pub(crate) fn may_start(&self) -> Result<(), String> {
        if self.desk()?.paused {
            return Err(
                "The agents are paused, so nothing starts. Resume them in Plumb first.".into(),
            );
        }
        Ok(())
    }
}

/// A time as this Mac's clock shows it, such as `%Y-%m-%d`. Through `date`, which is on every Mac
/// and Linux: Plumb needs nothing else from a time zone.
pub fn clock(at: u64, how: &str) -> Option<String> {
    let mut date = std::process::Command::new("date");
    if cfg!(target_os = "macos") {
        date.args(["-r", &at.to_string()]);
    } else {
        date.args(["-d", &format!("@{at}")]);
    }
    let out = date
        .env("LC_ALL", "C")
        .arg(format!("+{how}"))
        .output()
        .ok()?;
    let said = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (out.status.success() && !said.is_empty()).then_some(said)
}

/// Whether the next ready feature starts by itself.
pub fn start_by_itself(store: &Store, on: bool) -> Result<(), String> {
    let _lock = store.lock()?;
    let mut d = store.desk()?;
    d.next = on;
    d.from = now();
    store.save_desk(&d)
}

/// Nothing new starts from here on. What runs rests at the end of its step, or is stopped `at_once`.
/// Either way its work is kept, and `resume` goes on with it.
pub fn pause(store: &Store, at_once: bool) -> Result<(), String> {
    let lock = store.lock()?;
    let mut d = store.desk()?;
    d.paused = true;
    store.save_desk(&d)?;
    drop(lock);
    if !at_once {
        return Ok(());
    }
    let talks = shape::open(store).into_iter().map(|(r, _)| r);
    let going = store.all().into_iter().chain(talks);
    for r in going.filter(|r| r.is_going() && store.is_live(r)) {
        // One that has just finished by itself has nothing to go on with.
        if let Ok(mut r) = stop(store, Some(&r.feature)) {
            let _lock = store.lock()?;
            r.by_pause = true;
            store.save(&r)?;
        }
    }
    Ok(())
}

/// Ends the pause, and goes on with everything it stopped. What is still at its step just goes on.
pub fn resume(store: &Store, plumb: &Path) -> Result<Vec<Started>, String> {
    let lock = store.lock()?;
    let mut d = store.desk()?;
    d.paused = false;
    d.from = now();
    store.save_desk(&d)?;
    let rests = |r: &Run| r.by_pause && r.state == State::Stopped;
    let builds: Vec<Run> = store.all().into_iter().filter(rests).collect();
    let talks = shape::open(store).into_iter().map(|(r, _)| r);
    let talks: Vec<Run> = talks.filter(rests).collect();
    drop(lock);

    let builds = builds.iter().map(|r| {
        // The Master hadn't answered, so it's asked again about what is ready now.
        let named = r.is_begun() || r.named;
        start(store, named.then_some(&*r.feature), plumb)
    });
    let talks = talks.iter().map(|r| shape::go_on(store, &r.feature, plumb));
    let (mut on, mut wrong) = (Vec::new(), Vec::new());
    for s in builds.chain(talks) {
        match s {
            Ok(s) => on.push(s),
            Err(e) => wrong.push(e),
        }
    }
    if wrong.is_empty() {
        Ok(on)
    } else {
        Err(wrong.join("\n"))
    }
}

/// Puts a run to rest when everything is paused. Asked between two steps, by the worker itself.
pub(crate) fn rests(store: &Store, run: &mut Run) -> Result<bool, String> {
    // With the lock, so that a Resume comes before this or finds it.
    let _lock = store.lock()?;
    if !store.desk()?.paused {
        return Ok(false);
    }
    run.rest(State::Stopped, 0);
    run.by_pause = true;
    store.save(run)?;
    Ok(true)
}

/// What starts by itself now: the run to go on with, or the first feature that is ready. None when
/// that is off, when one is being built, and when the last one was stopped or broke, because then
/// the owner looks first. `g` is what the files say.
pub fn due(
    store: &Store,
    g: &Graph,
    live: impl Fn(&Run) -> bool,
) -> Result<Option<String>, String> {
    let d = store.desk()?;
    if !d.next || d.paused {
        return Ok(None);
    }
    let runs = store.all();
    if runs.iter().any(|r| r.is_going() && live(r)) {
        return Ok(None);
    }
    let last = runs.iter().max_by_key(|r| r.heard);
    if let Some(r) = last.filter(|r| r.heard >= d.from)
        && (matches!(r.state, State::Stopped | State::Broke { .. })
            || !r.is_begun() && r.state == State::TimeUp)
    {
        return Ok(None);
    }
    if let Some(r) = runs.iter().rev().find(|r| broke_off(r)) {
        return Ok(Some(r.name()));
    }
    let mut g = g.clone();
    store.overlay_due(&mut g, &runs)?;
    let next = plumb_core::stage::next(&g).ready.into_iter().next();
    Ok(next.map(|r| r.id.to_string()))
}
