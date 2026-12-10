//! A repo's intent in memory: the per-file models, and the graph derived from them.
//!
//! Cold open reads every file under the intent folder. `update` (M1 step 8+) re-parses one
//! file and rebuilds links and lint in memory (format-spec §10, architecture §4.3).

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::model::{Graph, RelPath};

#[derive(Debug)]
pub enum LoadError {
    /// `<root>/<config.root>` is missing or not a folder.
    NoIntentDir(PathBuf),
    Io(PathBuf, std::io::Error),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::NoIntentDir(p) => write!(f, "no intent folder at {}", p.display()),
            LoadError::Io(p, e) => write!(f, "{}: {e}", p.display()),
        }
    }
}

impl std::error::Error for LoadError {}

pub struct Workspace {
    root: PathBuf,
    config: Config,
    /// Every file under the intent folder, repo-relative, sorted.
    files: Vec<RelPath>,
    graph: Graph,
}

impl Workspace {
    /// Opens the repo at `root`. Unreadable sub-folders are skipped here;
    /// they become `parse` issues once parsing lands.
    pub fn open(root: &Path) -> Result<Self, LoadError> {
        let config = Config::default();
        let intent_dir = root.join(&config.root);
        if !intent_dir.is_dir() {
            return Err(LoadError::NoIntentDir(intent_dir));
        }
        let mut files = Vec::new();
        walk(root, &intent_dir, &mut files).map_err(|e| LoadError::Io(intent_dir.clone(), e))?;
        files.sort();
        let graph = Graph::empty(config.root.clone());
        Ok(Workspace {
            root: root.to_path_buf(),
            config,
            files,
            graph,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn files(&self) -> &[RelPath] {
        &self.files
    }

    pub fn graph(&self) -> &Graph {
        &self.graph
    }
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<RelPath>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            // A sub-folder that can't be read must not stop the rest (format-spec §10).
            let _ = walk(root, &path, out);
        } else if kind.is_file()
            && let Ok(rel) = path.strip_prefix(root)
        {
            let rel: Vec<_> = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect();
            out.push(rel.join("/").into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shopfront() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront")
    }

    #[test]
    fn lists_shopfront_files_sorted_and_relative() {
        let ws = Workspace::open(&shopfront()).unwrap();
        let files: Vec<&str> = ws.files().iter().map(|f| &**f).collect();
        assert_eq!(files.first(), Some(&"intent/_foundation/glossary.md"));
        assert!(files.contains(&"intent/designs/system/input.html"));
        assert!(files.contains(&"intent/what/checkout.md"));
        assert!(files.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn missing_intent_folder_is_an_error_not_a_panic() {
        let err = Workspace::open(Path::new("/definitely/not/here"))
            .err()
            .unwrap();
        assert!(matches!(err, LoadError::NoIntentDir(_)));
    }
}
