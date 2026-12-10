//! The project panel's rows (SHELL-9, SHELL-12): which folders and files show, given what is
//! folded. Pure, so folding and keyboard moves are tested without a window.

use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A folder; `key` is its path under the intent folder, such as `features` or `designs/system`.
    Dir {
        key: String,
        name: String,
        depth: usize,
        folded: bool,
    },
    /// A file; `path` is repo-relative.
    File {
        path: String,
        name: String,
        depth: usize,
    },
}

impl Entry {
    pub fn id(&self) -> &str {
        match self {
            Entry::Dir { key, .. } => key,
            Entry::File { path, .. } => path,
        }
    }
}

/// The rows to show for `files` (repo-relative, sorted) under `root`, hiding what sits in a
/// folded folder. Depth 1 is directly under the root row.
pub fn entries(files: &[String], root: &str, folded: &BTreeSet<String>) -> Vec<Entry> {
    let prefix = format!("{root}/");
    let mut out = vec![];
    let mut open_dirs: Vec<String> = vec![];
    for path in files {
        let rel = path.strip_prefix(&prefix).unwrap_or(path);
        let parts: Vec<&str> = rel.split('/').collect();
        let dirs = parts.len().saturating_sub(1);
        let mut hidden = false;
        for d in 0..dirs {
            let key = parts.get(..=d).unwrap_or_default().join("/");
            if open_dirs.get(d) != Some(&key) {
                open_dirs.truncate(d);
                open_dirs.push(key.clone());
                if !hidden {
                    out.push(Entry::Dir {
                        name: parts.get(d).copied().unwrap_or_default().to_owned(),
                        depth: d + 1,
                        folded: folded.contains(&key),
                        key: key.clone(),
                    });
                }
            }
            hidden |= folded.contains(&key);
        }
        open_dirs.truncate(dirs);
        if !hidden {
            out.push(Entry::File {
                path: path.clone(),
                name: parts.last().copied().unwrap_or(rel).to_owned(),
                depth: dirs + 1,
            });
        }
    }
    out
}

/// The intent rows, then the docs rows (DOCS-1), and where the docs start. Docs folders sit
/// at depth 0 like the intent root, and their keys are repo paths such as `docs` or
/// `docs/adr`, which is also what [`ancestors`] gives for a doc.
pub fn with_docs(
    files: &[String],
    root: &str,
    doc_files: &[String],
    folded: &BTreeSet<String>,
) -> (Vec<Entry>, usize) {
    let mut out = entries(files, root, folded);
    let start = out.len();
    out.extend(entries(doc_files, "", folded).into_iter().map(|e| match e {
        Entry::Dir {
            key,
            name,
            depth,
            folded,
        } => Entry::Dir {
            key,
            name,
            depth: depth - 1,
            folded,
        },
        Entry::File { path, name, depth } => Entry::File {
            path,
            name,
            depth: depth - 1,
        },
    }));
    (out, start)
}

/// The folder keys that hold `path`, outermost first: `intent/a/b/x.md` → `a`, `a/b`.
pub fn ancestors(path: &str, root: &str) -> Vec<String> {
    let rel = path.strip_prefix(&format!("{root}/")).unwrap_or(path);
    let parts: Vec<&str> = rel.split('/').collect();
    (1..parts.len())
        .map(|n| parts.get(..n).unwrap_or_default().join("/"))
        .collect()
}

/// What a key does in the focused panel (SHELL-12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Select(String),
    Fold(String),
    Unfold(String),
    Open(String),
    None,
}

/// ↑ and ↓ move, → unfolds a folder (or steps into it), ← folds it (or goes to the folder
/// holding a file), Enter opens a file or toggles a folder. `sel` is an [`Entry::id`].
pub fn key(entries: &[Entry], sel: Option<&str>, key: &str) -> Action {
    let at = sel.and_then(|s| entries.iter().position(|e| e.id() == s));
    let pick = |i: usize| {
        entries
            .get(i)
            .map_or(Action::None, |e| Action::Select(e.id().to_owned()))
    };
    let Some(i) = at else {
        return match key {
            "down" | "up" => pick(0),
            _ => Action::None,
        };
    };
    let Some(cur) = entries.get(i) else {
        return Action::None;
    };
    match (key, cur) {
        ("down", _) => pick((i + 1).min(entries.len().saturating_sub(1))),
        ("up", _) => pick(i.saturating_sub(1)),
        (
            "right",
            Entry::Dir {
                key, folded: true, ..
            },
        ) => Action::Unfold(key.clone()),
        ("right", Entry::Dir { .. }) => pick(i + 1),
        (
            "left",
            Entry::Dir {
                key, folded: false, ..
            },
        ) => Action::Fold(key.clone()),
        ("left", e) => {
            // The nearest folder above with a smaller depth holds it.
            let depth = match e {
                Entry::Dir { depth, .. } | Entry::File { depth, .. } => *depth,
            };
            entries
                .get(..i)
                .unwrap_or_default()
                .iter()
                .rev()
                .find(|p| matches!(p, Entry::Dir { depth: d, .. } if *d < depth))
                .map_or(Action::None, |p| Action::Select(p.id().to_owned()))
        }
        ("enter", Entry::File { path, .. }) => Action::Open(path.clone()),
        (
            "enter",
            Entry::Dir {
                key, folded: true, ..
            },
        ) => Action::Unfold(key.clone()),
        ("enter", Entry::Dir { key, .. }) => Action::Fold(key.clone()),
        _ => Action::None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn docs_follow_the_intent_rows_and_fold() {
        use super::{Entry, with_docs};
        let files = vec!["intent/a.md".to_owned()];
        let docs = vec!["docs/adr/1.md".to_owned(), "docs/spec.md".to_owned()];
        let (all, start) = with_docs(&files, "intent", &docs, &Default::default());
        assert_eq!(start, 1);
        let ids: Vec<&str> = all.iter().map(Entry::id).collect();
        assert_eq!(
            ids,
            [
                "intent/a.md",
                "docs",
                "docs/adr",
                "docs/adr/1.md",
                "docs/spec.md"
            ]
        );
        assert!(matches!(all.get(1), Some(Entry::Dir { depth: 0, name, .. }) if name == "docs"));
        let folded = ["docs/adr".to_owned()].into_iter().collect();
        let (all, _) = with_docs(&files, "intent", &docs, &folded);
        assert_eq!(all.len(), 4);
        assert_eq!(
            super::ancestors("docs/adr/1.md", "intent"),
            ["docs", "docs/adr"]
        );
    }

    use super::*;

    fn files() -> Vec<String> {
        [
            "intent/_foundation/rules.md",
            "intent/designs/a.html",
            "intent/designs/system/input.html",
            "intent/features/checkout.md",
            "intent/features/signup.md",
            "intent/goals/grow.md",
        ]
        .map(String::from)
        .to_vec()
    }

    fn ids(e: &[Entry]) -> Vec<&str> {
        e.iter().map(Entry::id).collect()
    }

    #[test]
    fn everything_shows_when_nothing_is_folded() {
        let e = entries(&files(), "intent", &BTreeSet::new());
        assert_eq!(
            ids(&e),
            [
                "_foundation",
                "intent/_foundation/rules.md",
                "designs",
                "intent/designs/a.html",
                "designs/system",
                "intent/designs/system/input.html",
                "features",
                "intent/features/checkout.md",
                "intent/features/signup.md",
                "goals",
                "intent/goals/grow.md",
            ]
        );
        assert!(matches!(e[5], Entry::File { depth: 3, .. }));
    }

    #[test]
    fn a_folded_folder_hides_its_files_and_subfolders() {
        let folded = BTreeSet::from(["designs".to_owned(), "features".to_owned()]);
        let e = entries(&files(), "intent", &folded);
        assert_eq!(
            ids(&e),
            [
                "_foundation",
                "intent/_foundation/rules.md",
                "designs",
                "features",
                "goals",
                "intent/goals/grow.md",
            ]
        );
        assert!(matches!(&e[3], Entry::Dir { folded: true, .. }));
    }

    #[test]
    fn a_folded_subfolder_hides_only_itself() {
        let folded = BTreeSet::from(["designs/system".to_owned()]);
        let e = entries(&files(), "intent", &folded);
        assert!(ids(&e).contains(&"designs/system"));
        assert!(!ids(&e).contains(&"intent/designs/system/input.html"));
        assert!(ids(&e).contains(&"intent/designs/a.html"));
    }

    #[test]
    fn keys_move_fold_and_open() {
        let none = BTreeSet::new();
        let e = entries(&files(), "intent", &none);
        let sel = |a: Action| match a {
            Action::Select(s) => s,
            other => panic!("{other:?}"),
        };
        assert_eq!(sel(key(&e, None, "down")), "_foundation");
        assert_eq!(
            sel(key(&e, Some("_foundation"), "down")),
            "intent/_foundation/rules.md"
        );
        assert_eq!(sel(key(&e, Some("_foundation"), "up")), "_foundation");
        assert_eq!(
            sel(key(&e, Some("intent/goals/grow.md"), "down")),
            "intent/goals/grow.md"
        );
        assert_eq!(
            key(&e, Some("features"), "left"),
            Action::Fold("features".into())
        );
        assert_eq!(
            sel(key(&e, Some("features"), "right")),
            "intent/features/checkout.md"
        );
        assert_eq!(
            sel(key(&e, Some("intent/features/signup.md"), "left")),
            "features"
        );
        assert_eq!(
            sel(key(&e, Some("intent/designs/system/input.html"), "left")),
            "designs/system"
        );
        assert_eq!(
            key(&e, Some("intent/features/signup.md"), "enter"),
            Action::Open("intent/features/signup.md".into())
        );
        let folded = BTreeSet::from(["features".to_owned()]);
        let e = entries(&files(), "intent", &folded);
        assert_eq!(
            key(&e, Some("features"), "right"),
            Action::Unfold("features".into())
        );
        assert_eq!(
            key(&e, Some("features"), "enter"),
            Action::Unfold("features".into())
        );
    }

    #[test]
    fn ancestors_are_the_folders_to_unfold() {
        assert_eq!(
            ancestors("intent/designs/system/input.html", "intent"),
            ["designs", "designs/system"]
        );
        assert!(ancestors("intent/top.md", "intent").is_empty());
    }
}
