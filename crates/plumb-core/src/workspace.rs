//! A repo's intent in memory: the per-file models, the docs they link to, and the graph
//! derived from them. `update` re-parses one file and rebuilds links and lint in memory
//! (format-spec §10, architecture §4.3).

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::file::{FileModel, Target, parse_file, text_hash};
use crate::foundation;
use crate::ids;
use crate::link::{self, DocStore};
use crate::model::{Code, Graph, Issue, RelPath};
use crate::patch;
use crate::text::Pos;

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
    /// The repo root on disk; `None` for an in-memory workspace (tests, previews).
    root: Option<PathBuf>,
    config: Config,
    config_issues: Vec<Issue>,
    texts: BTreeMap<RelPath, String>,
    files: BTreeMap<RelPath, FileModel>,
    docs: DocStore,
    graph: Graph,
}

impl Workspace {
    /// Opens the repo at `root` and reads every file under its intent folder.
    pub fn open(root: &Path) -> Result<Self, LoadError> {
        let (config, config_issues) = match fs::read_to_string(root.join("intent.toml")) {
            Ok(t) => match Config::from_toml(&t) {
                Ok(c) => (c, vec![]),
                Err(e) => (
                    Config::default(),
                    vec![Issue {
                        code: Code::Parse,
                        severity: Code::Parse.severity(),
                        file: "intent.toml".into(),
                        pos: Pos { line: 1, col: 1 },
                        message: format!(
                            "intent.toml isn't valid ({e}). Defaults are used until it is fixed."
                        ),
                        ids: vec![],
                        ignored: false,
                    }],
                ),
            },
            Err(_) => (Config::default(), vec![]),
        };
        let intent_dir = root.join(&config.root);
        if !intent_dir.is_dir() {
            return Err(LoadError::NoIntentDir(intent_dir));
        }
        let mut paths = Vec::new();
        walk(root, &intent_dir, &mut paths).map_err(|e| LoadError::Io(intent_dir.clone(), e))?;
        paths.sort();
        let mut ws = Workspace {
            root: Some(root.to_path_buf()),
            config,
            config_issues,
            texts: BTreeMap::new(),
            files: BTreeMap::new(),
            docs: DocStore::default(),
            graph: Graph::empty(""),
        };
        for p in paths {
            // Non-UTF-8 files (images) are kept as present but not parsed.
            let text = fs::read(root.join(&*p))
                .map(|b| String::from_utf8(b).unwrap_or_default())
                .unwrap_or_default();
            ws.put(p, text);
        }
        ws.rebuild();
        Ok(ws)
    }

    /// A workspace from `(repo-relative path, text)` pairs, with no disk access. Files under
    /// the intent folder are parsed; the others are docs that links and rules can point at.
    pub fn in_memory(files: &[(&str, &str)]) -> Self {
        let mut ws = Workspace {
            root: None,
            config: Config::default(),
            config_issues: vec![],
            texts: BTreeMap::new(),
            files: BTreeMap::new(),
            docs: DocStore::default(),
            graph: Graph::empty(""),
        };
        if let Some(c) = files
            .iter()
            .find(|(p, _)| *p == "intent.toml")
            .and_then(|(_, t)| Config::from_toml(t).ok())
        {
            ws.config = c;
        }
        for (p, t) in files {
            if *p == "intent.toml" {
                continue;
            }
            if ws.is_intent(p) {
                ws.put((*p).into(), (*t).to_owned());
            } else {
                ws.docs
                    .entries
                    .insert((*p).to_owned(), Some((*t).to_owned()));
            }
        }
        ws.rebuild();
        ws
    }

    fn is_intent(&self, path: &str) -> bool {
        path.strip_prefix(self.config.root.as_str())
            .is_some_and(|r| r.starts_with('/'))
    }

    fn put(&mut self, path: RelPath, text: String) {
        if self
            .files
            .get(&path)
            .is_some_and(|f| f.hash == text_hash(&text))
        {
            return;
        }
        let model = parse_file(&path, &text, &self.config);
        self.files.insert(path.clone(), model);
        self.texts.insert(path, text);
    }

    /// A file changed (`Some`) or was deleted (`None`). Intent files are re-parsed; other
    /// files update the docs that rules and links point at. Links and lint are then rebuilt.
    pub fn update(&mut self, path: &str, text: Option<String>) {
        if self.is_intent(path) {
            match text {
                Some(t) => self.put(path.into(), t),
                None => {
                    self.files.remove(path);
                    self.texts.remove(path);
                }
            }
        } else {
            match text {
                Some(t) => {
                    self.docs.entries.insert(path.to_owned(), Some(t));
                }
                None => {
                    self.docs.entries.remove(path);
                }
            }
        }
        self.rebuild();
    }

    fn rebuild(&mut self) {
        if let Some(root) = &self.root {
            load_docs(root, &self.files, &mut self.docs);
        }
        self.graph = link::build(
            &self.files,
            &self.docs,
            &self.config,
            self.config_issues.clone(),
        );
        if let Some(i) = old_layout(&self.config.root, self.files.keys()) {
            // Nothing in an old-layout repo is read, so every other issue would be noise.
            self.graph.issues = vec![i];
        }
    }

    /// What `plumb migrate` would change to move this repo to goals, features and specs.
    pub fn migration(&self) -> crate::migrate::Migration {
        crate::migrate::plan(
            &self.config.root,
            self.texts.iter().map(|(p, t)| (&**p, t.as_str())),
        )
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn files(&self) -> impl Iterator<Item = &FileModel> {
        self.files.values()
    }

    pub fn file(&self, path: &str) -> Option<&FileModel> {
        self.files.get(path)
    }

    pub fn text(&self, path: &str) -> Option<&str> {
        self.texts.get(path).map(String::as_str)
    }

    pub fn doc_text(&self, path: &str) -> Option<&str> {
        self.docs.text(path)
    }

    /// The Read view of a Markdown file: blocks with styled spans and resolved links.
    /// The status names in order, from `statuses.md` or the defaults (idea → agreed → built
    /// → live → retired).
    pub fn status_order(&self) -> Vec<String> {
        crate::link::status_defs(&self.files)
            .into_iter()
            .map(|s| s.name)
            .collect()
    }

    /// Tells whether a spec with a status is built, as `Stage::Done` counts it.
    pub fn built(&self) -> impl Fn(&str) -> bool + use<> {
        let statuses = crate::link::status_defs(&self.files);
        move |status| crate::stage::is_built(&statuses, status)
    }

    pub fn render(&self, path: &str) -> Option<crate::render::Doc> {
        let text = self.text(path).or_else(|| self.doc_text(path))?;
        Some(self.render_text(path, text))
    }

    /// Renders any Markdown text at `path`. A file that is not an intent file still gets
    /// its hashtags and relative links (DOCS-2).
    pub fn render_text(&self, path: &str, text: &str) -> crate::render::Doc {
        let section = |doc: &str, fragment: &str| {
            crate::foundation::section_line(self.doc_text(doc)?, fragment)
        };
        match self.file(path) {
            Some(f) => crate::render::render(text, path, Some(f), self.graph(), &section),
            None => {
                let f = crate::file::doc_links(path, text);
                crate::render::render(text, path, Some(&f), self.graph(), &section)
            }
        }
    }

    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// GUIDE-6: the next free number for a what prefix. Counts every ID in the current
    /// files, retired whats and ledger rows included (format-spec §9).
    pub fn next_id(&self, prefix: &str) -> Option<String> {
        if !ids::is_prefix(prefix) {
            return None;
        }
        let max = self
            .graph
            .nodes
            .iter()
            .map(|n| &*n.id)
            .chain(
                self.files
                    .values()
                    .flat_map(|f| f.facts.ledger.iter().map(|r| &*r.id)),
            )
            .filter_map(|id| {
                id.strip_prefix(prefix)?
                    .strip_prefix('-')?
                    .parse::<u64>()
                    .ok()
            })
            .max()
            .unwrap_or(0);
        Some(format!("{prefix}-{}", max + 1))
    }

    /// GUIDE-5: the rules file with `rule`'s `Source hash` set to the hash of its source
    /// section now. Returns the new text; writing it is the caller's job.
    pub fn rehash(&self, rule: &str) -> Result<Rehash, String> {
        let (file, s) = self
            .files
            .values()
            .find_map(|f| {
                f.facts
                    .rule_sources
                    .iter()
                    .find(|s| &*s.rule == rule)
                    .map(|s| (f, s))
            })
            .ok_or_else(|| format!("{rule} is not a rule with a Source: line"))?;
        let doc = self
            .docs
            .text(&s.path)
            .or_else(|| self.text(&s.path))
            .ok_or_else(|| format!("{} can't be read", s.path))?;
        let section = if s.fragment.is_empty() {
            Some(doc.trim())
        } else {
            foundation::source_section(doc, &s.fragment)
        }
        .ok_or_else(|| format!("{} has no heading #{}", s.path, s.fragment))?;
        let new = foundation::short_hash(section);
        let text = self
            .text(&file.path)
            .ok_or("the rules file can't be read")?;
        let updated = match &s.hash_range {
            Some(r) => patch::replace(text, r.clone(), &new),
            None => patch::replace(
                text,
                s.line_end..s.line_end,
                &format!("\n{}Source hash: {new}", s.prefix),
            ),
        }
        .ok_or("the rules file changed while reading it; try again")?;
        Ok(Rehash {
            file: file.path.clone(),
            text: updated,
            old: s.hash.clone(),
            new,
            line: s.hash_key_pos.unwrap_or(s.key_pos).line,
        })
    }
}

/// The result of [`Workspace::rehash`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rehash {
    pub file: RelPath,
    pub text: String,
    pub old: Option<String>,
    pub new: String,
    pub line: u32,
}

/// Reads every doc outside the intent folder that a link or a rule source points at, once.
/// The v0.1 layout (`why/`, `what/`) is not read (format-spec §11.22). Its first Markdown file
/// gets one `old-layout` issue, which replaces all others.
fn old_layout<'a>(root: &str, paths: impl Iterator<Item = &'a RelPath>) -> Option<Issue> {
    let file = paths.into_iter().find(|p| {
        let Some(rel) = p.strip_prefix(root).and_then(|r| r.strip_prefix('/')) else {
            return false;
        };
        matches!(rel.split('/').collect::<Vec<_>>().as_slice(),
            ["why" | "what", f] if f.ends_with(".md"))
    })?;
    Some(Issue {
        code: Code::OldLayout,
        severity: Code::OldLayout.severity(),
        file: file.clone(),
        pos: Pos { line: 1, col: 1 },
        message: format!(
            "This repo uses the old layout ({root}/why/ and {root}/what/), which is no longer read. Run `plumb migrate` to move it to {root}/goals/ and {root}/features/."
        ),
        ids: vec![],
        ignored: false,
    })
}

fn load_docs(root: &Path, files: &BTreeMap<RelPath, FileModel>, docs: &mut DocStore) {
    let wanted = files.values().flat_map(|f| {
        f.refs.iter().filter_map(|r| match &r.target {
            Target::Doc(Ok(p)) => Some(p.clone()),
            _ => None,
        })
    });
    for p in wanted {
        if docs.entries.contains_key(&p) || files.contains_key(p.as_str()) {
            continue;
        }
        let full = root.join(&p);
        if full.is_file() {
            let text = fs::read(&full).ok().and_then(|b| String::from_utf8(b).ok());
            docs.entries.insert(p, text);
        } else if full.is_dir() {
            docs.entries.insert(p, None);
        }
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
    fn opens_shopfront() {
        let ws = Workspace::open(&shopfront()).unwrap();
        assert!(ws.file("intent/features/checkout.md").is_some());
        assert!(ws.doc_text("docs/billing.md").is_some());
        assert!(ws.graph().node("CHECKOUT-5").is_some());
    }

    #[test]
    fn missing_intent_folder_is_an_error_not_a_panic() {
        let err = Workspace::open(Path::new("/definitely/not/here"))
            .err()
            .unwrap();
        assert!(matches!(err, LoadError::NoIntentDir(_)));
    }

    #[test]
    fn next_id_counts_retired_whats() {
        let ws = Workspace::open(&shopfront()).unwrap();
        assert_eq!(ws.next_id("ADDRESS").as_deref(), Some("ADDRESS-3"));
        assert_eq!(ws.next_id("CHECKOUT").as_deref(), Some("CHECKOUT-7"));
        assert_eq!(ws.next_id("NEW").as_deref(), Some("NEW-1"));
        assert_eq!(ws.next_id("bad"), None);
    }

    #[test]
    fn rehash_updates_or_adds_the_hash() {
        let ws = Workspace::open(&shopfront()).unwrap();
        let r = ws.rehash("RULE-REFUND").unwrap();
        assert_eq!(
            (r.old.as_deref(), r.new.as_str(), r.line),
            (Some("5d1c0a2"), "a879d11", 11)
        );
        assert!(r.text.contains("  - Source hash: a879d11\n"));
        assert!(ws.rehash("RULE-VAT").is_err());

        let rules =
            "# R\n\n## Rules\n\n- **RULE-X** X.\n  - Source: docs/a.md#a\n- **RULE-Y** Y.\n";
        let ws = Workspace::in_memory(&[
            ("intent/_foundation/rules.md", rules),
            ("docs/a.md", "## A\n\nx\n"),
        ]);
        let r = ws.rehash("RULE-X").unwrap();
        assert!(
            r.text
                .contains("  - Source: docs/a.md#a\n  - Source hash: "),
            "{}",
            r.text
        );
        let mut ws = ws;
        ws.update("intent/_foundation/rules.md", Some(r.text));
        assert!(ws.graph().issues.is_empty(), "{:?}", ws.graph().issues);
    }

    #[test]
    fn update_reparses_one_file() {
        let mut ws = Workspace::in_memory(&[
            (
                "intent/goals/a.md",
                "---\nid: A\nmetric: m\ntarget: t\nmission: M\n---\n# A\n",
            ),
            (
                "intent/vision.md",
                "# V\n\nWhy.\n\n## Missions\n\n1. **M** One.\n",
            ),
        ]);
        assert_eq!(ws.graph().issues.len(), 1); // orphan-goal
        ws.update(
            "intent/features/f.md",
            Some("---\nid: F\ngoals: [A]\n---\n# F\n".into()),
        );
        assert!(ws.graph().issues.is_empty(), "{:?}", ws.graph().issues);
        ws.update("intent/features/f.md", None);
        assert_eq!(ws.graph().issues.len(), 1);
    }
}
