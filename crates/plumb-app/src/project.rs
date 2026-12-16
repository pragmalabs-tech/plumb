//! The open repo: the core `Workspace`, a file watcher, and re-parsing (architecture §8.2).
//!
//! Re-parsing happens on the main thread: an update of one file takes a few milliseconds
//! (architecture §5), so views read the graph directly and never lock.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui_kit::{Context, EventEmitter, Task};
use notify::{RecursiveMode, Watcher as _};
use plumb_core::Workspace;

/// Edits closer together than this are applied as one batch.
const DEBOUNCE: Duration = Duration::from_millis(50);

pub enum ProjectEvent {
    /// The graph changed. Views re-render from it.
    Changed,
}

pub struct Loaded {
    root: PathBuf,
    ws: Workspace,
    parse_time: Duration,
}

pub struct Project {
    pub root: PathBuf,
    pub ws: Workspace,
    pub branch: Option<String>,
    pub parsed_at: Instant,
    /// How long the last update took.
    pub parse_time: Duration,
    /// Bumped on every change, so views can cache what they derive from the graph.
    pub generation: u64,
    /// Every file in the intent folder, repo-relative and sorted.
    pub files: Vec<String>,
    /// The Markdown files in the docs folders (DOCS-1), repo-relative and sorted.
    pub doc_files: Vec<String>,
    _watcher: Option<notify::RecommendedWatcher>,
    _task: Task<()>,
}

impl EventEmitter<ProjectEvent> for Project {}

/// The current branch of the git repo that holds `root` (it may be a parent folder).
pub fn read_branch(root: &Path) -> Option<String> {
    let git = root
        .ancestors()
        .map(|a| a.join(".git"))
        .find(|g| g.is_dir())?;
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    Some(match head.strip_prefix("ref: refs/heads/") {
        Some(b) => b.to_owned(),
        None => head.chars().take(7).collect(),
    })
}

/// Paths the watcher reports that can't change intent: build output and git internals.
fn ignored(rel: &str) -> bool {
    rel.starts_with(".git/") && rel != ".git/HEAD"
        || rel.starts_with("target/")
        || rel.contains("/target/")
        || rel.contains("node_modules/")
        || rel.ends_with(".DS_Store")
}

impl Project {
    /// Reads and parses a repo. Done before the entity exists, so a failure is just an error.
    pub fn load(root: &Path) -> Result<Loaded, String> {
        let root = root
            .canonicalize()
            .map_err(|e| format!("{}: {e}", root.display()))?;
        let started = Instant::now();
        let ws = Workspace::open(&root).map_err(|e| format!("{}: {e:?}", root.display()))?;
        Ok(Loaded {
            root,
            ws,
            parse_time: started.elapsed(),
        })
    }

    pub fn new(loaded: Loaded, cx: &mut Context<Self>) -> Self {
        let Loaded {
            root,
            ws,
            parse_time,
        } = loaded;

        let (tx, rx) = async_channel::unbounded::<PathBuf>();
        // The watcher has a thread of its own, and gpui's tests fail when another thread wakes the
        // app: a test that changes files says so itself.
        let watcher = if cfg!(test) {
            None
        } else {
            notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
                if let Ok(ev) = res {
                    for p in ev.paths {
                        let _ = tx.try_send(p);
                    }
                }
            })
            .and_then(|mut w| w.watch(&root, RecursiveMode::Recursive).map(|()| w))
            .ok()
        };

        let task = cx.spawn(async move |this, cx| {
            while let Ok(first) = rx.recv().await {
                cx.background_executor().timer(DEBOUNCE).await;
                let mut batch = vec![first];
                while let Ok(p) = rx.try_recv() {
                    batch.push(p);
                }
                if this.update(cx, |p, cx| p.apply(batch, cx)).is_err() {
                    break;
                }
            }
        });

        let mut p = Project {
            files: vec![],
            doc_files: vec![],
            branch: read_branch(&root),
            root,
            ws,
            parsed_at: Instant::now(),
            parse_time,
            generation: 0,
            _watcher: watcher,
            _task: task,
        };
        p.files = p.intent_files();
        p.doc_files = p.list_doc_files();
        p
    }

    pub fn rel(&self, abs: &Path) -> Option<String> {
        let rel = abs.strip_prefix(&self.root).ok()?;
        Some(rel.to_string_lossy().replace('\\', "/"))
    }

    pub fn abs(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    pub fn name(&self) -> String {
        self.root.file_name().map_or_else(
            || self.root.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    }

    /// A Markdown file in one of the docs folders, which Plumb shows but never writes.
    pub fn is_doc(&self, rel: &str) -> bool {
        rel.ends_with(".md")
            && self.ws.config().docs.iter().any(|d| {
                rel.strip_prefix(d.as_str())
                    .is_some_and(|r| r.starts_with('/'))
            })
            && !self.is_intent(rel)
    }

    pub fn is_intent(&self, rel: &str) -> bool {
        let root = &self.ws.config().root;
        rel.strip_prefix(root.as_str())
            .is_some_and(|r| r.starts_with('/'))
    }

    /// Reads one file again that Plumb itself wrote elsewhere than in `save`.
    pub fn reread(&mut self, rel: &str, cx: &mut Context<Self>) {
        self.apply(vec![self.abs(rel)], cx);
    }

    /// Files changed on disk: re-read the ones that matter and rebuild.
    fn apply(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let started = Instant::now();
        let mut rels: Vec<String> = paths
            .iter()
            .filter_map(|p| self.rel(p))
            .filter(|r| !ignored(r))
            .collect();
        rels.sort();
        rels.dedup();
        let mut changed = false;
        for rel in rels {
            if rel == ".git/HEAD" {
                self.branch = read_branch(&self.root);
                changed = true;
            } else if rel == "intent.toml" {
                if let Ok(ws) = Workspace::open(&self.root) {
                    self.ws = ws;
                    changed = true;
                }
            } else if self.is_doc(&rel) && self.ws.doc_text(&rel).is_none() {
                // A doc nothing cites: only the list and any open tab change.
                changed = true;
            } else if self.is_intent(&rel) && !self.abs(&rel).is_dir()
                || self.ws.doc_text(&rel).is_some()
            {
                let text = std::fs::read_to_string(self.abs(&rel)).ok();
                if text.as_deref() != self.ws.text(&rel).or_else(|| self.ws.doc_text(&rel)) {
                    self.ws.update(&rel, text);
                    changed = true;
                }
            }
        }
        if changed {
            self.parse_time = started.elapsed();
            self.changed(cx);
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.files = self.intent_files();
        self.doc_files = self.list_doc_files();
        self.parsed_at = Instant::now();
        self.generation += 1;
        cx.emit(ProjectEvent::Changed);
        cx.notify();
    }

    /// Writes a file the person edited in Source. Only files under the intent folder
    /// (RULE-LOCAL-WRITES); anything else is refused.
    pub fn save(&mut self, rel: &str, text: String, cx: &mut Context<Self>) -> Result<(), String> {
        if !self.is_intent(rel) {
            return Err(format!(
                "{rel} is outside {}/; Plumb only writes intent files.",
                self.ws.config().root
            ));
        }
        std::fs::write(self.abs(rel), &text).map_err(|e| format!("{rel}: {e}"))?;
        let started = Instant::now();
        self.ws.update(rel, Some(text));
        self.parse_time = started.elapsed();
        self.changed(cx);
        Ok(())
    }

    /// Every file in the intent folder, sorted, as repo-relative paths.
    pub fn intent_files(&self) -> Vec<String> {
        self.walk(&self.ws.config().root)
    }

    /// The Markdown files in the docs folders, sorted. A docs folder inside the intent
    /// folder is skipped: its files are already intent files.
    pub fn list_doc_files(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .ws
            .config()
            .docs
            .iter()
            .flat_map(|d| self.walk(d))
            .filter(|f| self.is_doc(f))
            .collect();
        out.sort();
        out.dedup();
        out
    }

    fn walk(&self, rel_dir: &str) -> Vec<String> {
        let mut out = vec![];
        let mut stack = vec![self.abs(rel_dir)];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&dir) else {
                continue;
            };
            for e in rd.flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') {
                    continue;
                }
                if p.is_dir() {
                    stack.push(p);
                } else if let Some(r) = self.rel(&p) {
                    out.push(r);
                }
            }
        }
        out.sort();
        out
    }
}
