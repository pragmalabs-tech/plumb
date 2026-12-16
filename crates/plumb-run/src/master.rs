//! MASTER-1: before a build starts, the Master looks at what is ready and can hold some of it.
//!
//! It can only be stricter than Plumb. What may be built is worked out from the files; its
//! answer only takes features out of that list.

use serde_json::Value;

use crate::store::{Hold, Phase, Run, State, Store};
use crate::{agent, git, owner, prompt, worker};

/// Asks about every ready feature at once, then builds the first one left. When the run's own
/// feature is held, the next goes ahead in its place, unless the owner named this one.
pub fn look(store: &Store, run: &mut Run) -> Result<(), String> {
    let copy = store.copy(&run.feature);
    let ws = git::workspace_at(&copy, &run.base)?;
    let mut g = ws.graph().clone();
    store.overlay(&mut g)?;
    let holds = store.holds()?;
    let mut ready = plumb_core::stage::next(&g).ready;
    // The only holds on a ready feature are the ones the owner lifted.
    ready.retain(|r| !holds.contains_key(&*r.id));
    let master = agent::agent(&ws, "master");
    let end = worker::ask(store, run, &master, &copy, prompt::master_answer(), |_| {
        prompt::master(&ws, &g, &ready, &master)
    })?;
    let Some(answer) = end else {
        return Ok(());
    };
    // Whatever it did to the copy, the Builder starts from `main`.
    git::clean(&copy)?;
    git::text(&copy, &["checkout", "-q", "-B", &run.branch(), &run.base])?;

    let _lock = store.lock()?;
    let mut holds = store.holds()?;
    for r in &ready {
        if let Some(why) = held(&answer, &r.id) {
            let lifted = false;
            holds
                .entry(r.id.to_string())
                .or_insert(Hold { why, lifted });
        }
    }
    store.save_holds(&holds)?;
    let Some(why) = holds.get(&run.feature).map(|h| h.why.clone()) else {
        run.phase = Phase::Build;
        run.limit_from = run.worked;
        return Ok(());
    };
    run.rest(State::Held { why, then: None }, 0);

    store.overlay(&mut g)?;
    let next = plumb_core::stage::next(&g).ready.into_iter().next();
    match next.filter(|_| !run.named) {
        Some(n) => instead(store, run, n.id.to_string(), n.title),
        None => {
            let _ = std::fs::remove_dir_all(&copy);
            Ok(())
        }
    }
}

/// The Master's reason, if it holds the feature.
fn held(answer: &Value, id: &str) -> Option<String> {
    let said = answer["features"].as_array()?;
    let a = said.iter().rfind(|a| a["id"] == *id)?;
    if a["clear"] != false {
        return None;
    }
    let why = a["why"].as_str().unwrap_or("");
    let why = why.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(if why.is_empty() {
        "it gave no reason".into()
    } else {
        why
    })
}

/// Goes on as the run of another feature, in the same copy and the same process. The Master has
/// just looked at it, or the owner lifted its hold, so it isn't asked again.
fn instead(store: &Store, run: &mut Run, id: String, title: String) -> Result<(), String> {
    let mut next = owner::first_run(store, id, title, run.base.clone())?;
    next.phase = Phase::Build;
    let (from, to) = (store.copy(&run.feature), store.copy(&next.feature));
    git::text(&from, &["branch", "-q", "-m", &next.branch()])?;
    let _ = std::fs::remove_dir_all(&to);
    std::fs::rename(&from, &to).map_err(|e| format!("{}: {e}", to.display()))?;

    // The new run knows its worker before the old one lets go, so `plumb stop` always finds it.
    store.save(&next)?;
    let worker = |r: &Run| store.dir(r).join("worker");
    std::fs::copy(worker(run), worker(&next)).map_err(|e| format!("{}: {e}", next.name()))?;
    if let State::Held { then, .. } = &mut run.state {
        *then = Some(next.name());
    }
    store.save(run)?;
    let _ = std::fs::remove_file(worker(run));
    *run = next;
    Ok(())
}
