//! How each repo was left: open tabs, dock width, folded folders (SHELL-11). Kept in the
//! person's own app folder, never in the repo (v1-scope "Decided defaults").

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RepoState {
    /// Repo-relative paths, in tab order.
    pub tabs: Vec<String>,
    pub active: usize,
    pub dock_width: Option<f32>,
    pub folded: Vec<String>,
}

/// Every repo's state, keyed by the repo's absolute path.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StateFile {
    pub repos: BTreeMap<String, RepoState>,
}

impl StateFile {
    /// A missing or unreadable file is an empty one: state is a convenience, never an error.
    pub fn parse(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

/// `$PLUMB_STATE_DIR/state.json`, else (in a screenshot build) `$PLUMB_SHOT/state.json`, else
/// the platform's app-state folder.
pub fn path() -> Option<PathBuf> {
    // A test that opens a repo in the app leaves the person's own layout alone.
    if cfg!(test) {
        return None;
    }
    if let Some(d) = std::env::var_os("PLUMB_STATE_DIR") {
        return Some(PathBuf::from(d).join("state.json"));
    }
    // Screenshot runs keep their state with their pictures, away from the person's own.
    if cfg!(feature = "shot") {
        return Some(PathBuf::from(std::env::var_os("PLUMB_SHOT")?).join("state.json"));
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let dir = if cfg!(target_os = "macos") {
        home.join("Library/Application Support/Plumb")
    } else if let Some(x) = std::env::var_os("XDG_STATE_HOME") {
        PathBuf::from(x).join("plumb")
    } else {
        home.join(".local/state/plumb")
    };
    Some(dir.join("state.json"))
}

pub fn load(root: &Path) -> RepoState {
    let Some(p) = path() else {
        return RepoState::default();
    };
    let text = std::fs::read_to_string(p).unwrap_or_default();
    StateFile::parse(&text)
        .repos
        .remove(&root.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Writes this repo's state, keeping the others'. Returns whether it was written.
pub fn save(root: &Path, s: &RepoState) -> bool {
    let Some(p) = path() else { return false };
    let mut file = StateFile::parse(&std::fs::read_to_string(&p).unwrap_or_default());
    file.repos
        .insert(root.to_string_lossy().into_owned(), s.clone());
    p.parent()
        .is_some_and(|d| std::fs::create_dir_all(d).is_ok())
        && std::fs::write(&p, file.to_text()).is_ok()
}

#[cfg(test)]
mod tests {
    use super::{RepoState, StateFile};

    #[test]
    fn round_trips_and_ignores_junk() {
        let mut f = StateFile::default();
        let s = RepoState {
            tabs: vec!["intent/features/tree.md".into()],
            active: 0,
            dock_width: Some(600.),
            folded: vec!["_foundation".into()],
        };
        f.repos.insert("/r".into(), s.clone());
        assert_eq!(StateFile::parse(&f.to_text()).repos.get("/r"), Some(&s));
        assert!(StateFile::parse("not json").repos.is_empty());
        // Fields added later default instead of failing.
        let old = StateFile::parse(r#"{"repos":{"/r":{"tabs":["a.md"]}}}"#);
        assert_eq!(old.repos.get("/r").map(|r| r.folded.len()), Some(0));
    }
}
