//! PROJECT-6: the owner puts the missions in another order, and the next pick follows it.

use std::path::Path;

use plumb_core::model::{Id, NodeData};
use plumb_core::{Workspace, patch};

use crate::store::Store;
use crate::{git, owner};

/// Moves a mission one place up or down in the vision. The next feature is chosen from what is
/// committed on `main`, so it's committed there. A folder that isn't a git repo has no store and
/// no runs: there the file is only written. Nothing about a run is touched, so a build goes on.
/// When anything fails the file is as it was.
pub fn move_mission(root: &Path, store: Option<&Store>, id: &str, up: bool) -> Result<(), String> {
    let _lock = store.map(Store::lock).transpose()?;
    if let Some(s) = store {
        owner::on_main(s, git::main_branch(&s.repo)?)?;
    }
    let ws = Workspace::open(root).map_err(|e| e.to_string())?;
    let file = format!("{}/vision.md", ws.config().root);
    let was = missions(&ws);
    let at = was.iter().position(|(m, _)| **m == *id);
    let at = at.ok_or(format!("there is no mission called {id} in {file}"))?;
    let other = if up { at.checked_sub(1) } else { Some(at + 1) };
    // The first can't go up, nor the last down.
    let Some((a, b)) = other.and_then(|o| Some((was.get(at)?, was.get(o)?))) else {
        return Ok(());
    };
    if let Some(s) = store
        && !git::text(&s.repo, &["status", "--porcelain", "--", &file])?.is_empty()
    {
        return Err(format!(
            "{file} has changes that aren't committed. Commit or undo them first, because the new order is committed there."
        ));
    }

    let before = ws.text(&file).unwrap_or("").to_owned();
    let mut want: Vec<Id> = was.iter().map(|(m, _)| m.clone()).collect();
    want.swap(at, if up { at - 1 } else { at + 1 });
    // Read back before it's written: it has to be the same vision in the order that was asked.
    let after = patch::swap_items(&before, a.1.clone(), b.1.clone()).filter(|t| {
        let errors = ws.graph().error_count();
        let mut with = ws;
        with.update(&file, Some(t.clone()));
        let is: Vec<Id> = missions(&with).into_iter().map(|(m, _)| m).collect();
        is == want && with.graph().error_count() <= errors
    });
    let after = after.ok_or(format!(
        "{file} is written in a way that Plumb can't change. Change it by hand."
    ))?;
    let path = root.join(&file);
    std::fs::write(&path, after).map_err(|e| format!("{file}: {e}"))?;
    let Some(s) = store else {
        return Ok(());
    };
    let subject = format!("Move {id} {}", if up { "up" } else { "down" });
    let commit = ["commit", "-q", "-m", &subject, "--only", "--", &file];
    git::text(&s.repo, &commit).map(|_| ()).map_err(|e| {
        let _ = std::fs::write(&path, before);
        format!("it can't be committed, so nothing changed: {e}")
    })
}

/// Each mission in order, and where it's written.
fn missions(ws: &Workspace) -> Vec<(Id, std::ops::Range<usize>)> {
    let nodes = ws.graph().nodes.iter();
    let mut out: Vec<_> = nodes
        .filter_map(|n| match &n.data {
            NodeData::Mission(m) => Some((m.order, (n.id.clone(), n.span?.range()))),
            _ => None,
        })
        .collect();
    out.sort_by_key(|(order, _)| *order);
    out.into_iter().map(|(_, m)| m).collect()
}
