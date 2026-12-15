//! `plumb migrate`: from the v0.1 layout (whys and whats) to goals, features and specs
//! (format-spec §11.22, NAMING-3), and a starting vision for a repo without one (VISION-4). Pure: it returns the moves and rewrites, and the caller
//! applies them. Only files under the intent folder are touched, and a second run finds
//! nothing to do.

use crate::model::RelPath;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Migration {
    /// `(from, to)`: files to rename, repo-relative.
    pub moves: Vec<(RelPath, RelPath)>,
    /// `(path, text)`: files whose text changes, at their path after the moves.
    pub writes: Vec<(RelPath, String)>,
    /// Files that can't move because the new path is already taken. Nothing is applied
    /// while there are any.
    pub conflicts: Vec<RelPath>,
}

impl Migration {
    pub fn is_empty(&self) -> bool {
        self.moves.is_empty() && self.writes.is_empty() && self.conflicts.is_empty()
    }
}

/// Plans the migration of every `(repo-relative path, text)` under `root`.
pub fn plan<'a>(root: &str, files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Migration {
    let files: Vec<(&str, &str)> = files.into_iter().collect();
    let mut m = Migration::default();
    let vision = format!("{root}/vision.md");
    // Any file there counts, so a vision someone wrote is never replaced.
    let needs_vision = !files.iter().any(|(p, _)| *p == vision);
    let mut has_intent = false;
    for &(path, text) in &files {
        let Some(rel) = path.strip_prefix(root).and_then(|r| r.strip_prefix('/')) else {
            continue;
        };
        let parts: Vec<&str> = rel.split('/').collect();
        let (new_path, kind) = match parts.as_slice() {
            ["why", f] if f.ends_with(".md") => (format!("{root}/goals/{f}"), Kind::Goal),
            ["what", f] if f.ends_with(".md") => (format!("{root}/features/{f}"), Kind::Feature),
            ["_foundation", "status.md"] => (path.to_owned(), Kind::Ledger),
            [.., f] if f.ends_with(".md") => (path.to_owned(), Kind::Markdown),
            [.., f] if f.ends_with(".html") => (path.to_owned(), Kind::Html),
            _ => continue,
        };
        if new_path != path {
            if files.iter().any(|(p, _)| *p == new_path) {
                m.conflicts.push(new_path.as_str().into());
                continue;
            }
            m.moves.push((path.into(), new_path.as_str().into()));
        }
        has_intent |= new_path.starts_with(&format!("{root}/goals/"))
            || new_path.starts_with(&format!("{root}/features/"));
        let mut new_text = rewrite(text, kind);
        if needs_vision && new_path.starts_with(&format!("{root}/goals/")) {
            new_text = with_mission(&new_text);
        }
        if new_text != text {
            m.writes.push((new_path.as_str().into(), new_text));
        }
    }
    if needs_vision && has_intent {
        m.writes.push((vision.as_str().into(), starting_vision()));
    }
    m
}

const FIRST_MISSION: &str = "MISSION-MAIN";

fn starting_vision() -> String {
    format!(
        "{}\n\n# Vision\n\nWhat is this product for, and who is it for? Write it here in a sentence or two, then remove the first line.\n\n## Missions\n\n1. **{FIRST_MISSION}** The most important thing to get right. Rename it, add the others below in order, and change `mission:` in each goal to match.\n\n## Not doing\n",
        crate::file::UNWRITTEN
    )
}

/// The goal with `mission:` as the last frontmatter key, unless it already names one.
fn with_mission(text: &str) -> String {
    let mut at = 0;
    for (n, line) in text.split_inclusive('\n').enumerate() {
        let body = line.trim_end_matches(['\n', '\r']);
        if n == 0 && body != "---" || body.starts_with("mission:") {
            break;
        }
        if n > 0 && body == "---" {
            let end = line.get(body.len()..).unwrap_or("\n");
            let (head, tail) = text.split_at(at);
            return format!("{head}mission: {FIRST_MISSION}{end}{tail}");
        }
        at += line.len();
    }
    text.to_owned()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Goal,
    Feature,
    Ledger,
    Markdown,
    Html,
}

fn rewrite(text: &str, kind: Kind) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut in_front = false;
    let mut fence: Option<&str> = None;
    let mut ledger_header_done = false;
    for (n, line) in text.split_inclusive('\n').enumerate() {
        let body = line.trim_end_matches(['\n', '\r']);
        let end = line.get(body.len()..).unwrap_or("");
        let mut new = common(body);
        if kind == Kind::Html {
            new = new.replace("data-what=", "data-spec=");
        } else if let Some(f) = fence {
            if body.trim_start().starts_with(f) {
                fence = None;
            }
        } else if n == 0 && body == "---" && matches!(kind, Kind::Goal | Kind::Feature) {
            in_front = true;
        } else if in_front {
            if body == "---" {
                in_front = false;
            } else if kind == Kind::Feature
                && let Some(rest) = body.strip_prefix("why:")
            {
                new = format!("goals:{rest}");
            }
        } else if let Some(f) = ["```", "~~~"]
            .into_iter()
            .find(|f| body.trim_start().starts_with(f))
        {
            fence = Some(f);
        } else if kind == Kind::Feature && body.trim_end() == "## What" {
            new = "## Specs".into();
        } else if kind == Kind::Feature && body.trim_end() == "## Why" {
            new = "## Purpose".into();
        } else if kind == Kind::Ledger && !ledger_header_done && is_ledger_header(body) {
            ledger_header_done = true;
            new = new.replacen("What", "Spec", 1);
        }
        out.push_str(&new);
        out.push_str(end);
    }
    out
}

/// Changes that apply in any file: ignore comments and relative links into the old folders.
fn common(line: &str) -> String {
    line.replace("intent: ignore orphan-why", "intent: ignore orphan-goal")
        .replace("](../what/", "](../features/")
        .replace("](../why/", "](../goals/")
}

/// `| What | Status | Since | Evidence |`, spaces aside.
fn is_ledger_header(line: &str) -> bool {
    let cells: Vec<String> = line
        .trim()
        .trim_matches('|')
        .split('|')
        .map(|c| c.trim().to_lowercase())
        .collect();
    cells == ["what", "status", "since", "evidence"]
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEATURE: &str = "---\nid: F\nwhy: [W]\nmilestone: M1\n---\n\n# F\n\nOne line.\n\n## Why\n\nBecause.\n\n```md\n## What\n```\n\n## What\n\n- **F-1** A thing. See [w](../why/w.md).\n  - Done when: it works.\n<!-- intent: ignore orphan-why -->\n";
    const GOAL: &str = "---\nid: W\nmetric: m\ntarget: t\n---\n\n# W\n\n## Why\n\nKept: goals have no Why section of their own.\n";
    const LEDGER: &str = "# Ledger\n\n| What | Status | Since | Evidence |\n|---|---|---|---|\n| F-1 | built | 2026-12-10 | commit abc1234 |\n";
    const DESIGN: &str = "<section data-state=\"a\" data-what=\"F-1\"></section>\n";

    fn run() -> Migration {
        plan(
            "intent",
            [
                ("intent/what/f.md", FEATURE),
                ("intent/why/w.md", GOAL),
                ("intent/_foundation/status.md", LEDGER),
                ("intent/designs/d.html", DESIGN),
                ("docs/x.md", "## What\n"),
            ],
        )
    }

    #[test]
    fn moves_folders_and_renames_keys_sections_and_attributes() {
        let m = run();
        assert_eq!(
            m.moves,
            [
                ("intent/what/f.md".into(), "intent/features/f.md".into()),
                ("intent/why/w.md".into(), "intent/goals/w.md".into()),
            ]
        );
        let text = |p: &str| {
            m.writes
                .iter()
                .find(|(w, _)| &**w == p)
                .map(|(_, t)| t.as_str())
        };
        assert_eq!(
            text("intent/features/f.md"),
            Some(
                "---\nid: F\ngoals: [W]\nmilestone: M1\n---\n\n# F\n\nOne line.\n\n## Purpose\n\nBecause.\n\n```md\n## What\n```\n\n## Specs\n\n- **F-1** A thing. See [w](../goals/w.md).\n  - Done when: it works.\n<!-- intent: ignore orphan-goal -->\n"
            )
        );
        // A goal's own text has nothing to rename; it gets the starting mission (VISION-4).
        assert_eq!(
            text("intent/goals/w.md").map(|t| t.lines().nth(4)),
            Some(Some("mission: MISSION-MAIN"))
        );
        assert!(text("intent/vision.md").is_some_and(|t| t.starts_with(crate::file::UNWRITTEN)));
        assert_eq!(
            text("intent/_foundation/status.md").map(|t| t.lines().nth(2)),
            Some(Some("| Spec | Status | Since | Evidence |"))
        );
        assert_eq!(
            text("intent/designs/d.html"),
            Some("<section data-state=\"a\" data-spec=\"F-1\"></section>\n")
        );
        assert!(m.conflicts.is_empty());
    }

    #[test]
    fn files_outside_the_intent_folder_are_never_touched() {
        let m = run();
        assert!(
            m.moves
                .iter()
                .all(|(f, t)| f.starts_with("intent/") && t.starts_with("intent/"))
        );
        assert!(m.writes.iter().all(|(p, _)| p.starts_with("intent/")));
    }

    #[test]
    fn a_second_run_changes_nothing() {
        let m = run();
        let mut after: Vec<(String, String)> = vec![];
        for (p, t) in [
            ("intent/what/f.md", FEATURE),
            ("intent/why/w.md", GOAL),
            ("intent/_foundation/status.md", LEDGER),
            ("intent/designs/d.html", DESIGN),
        ] {
            let to = m
                .moves
                .iter()
                .find(|(f, _)| &**f == p)
                .map_or(p, |(_, t)| &**t);
            let text = m
                .writes
                .iter()
                .find(|(w, _)| &**w == to)
                .map_or(t, |(_, t)| t);
            after.push((to.to_owned(), text.to_owned()));
        }
        let vision = m.writes.iter().find(|(w, _)| &**w == "intent/vision.md");
        after.push(("intent/vision.md".to_owned(), vision.unwrap().1.clone()));
        let again = plan(
            "intent",
            after.iter().map(|(p, t)| (p.as_str(), t.as_str())),
        );
        assert!(again.is_empty(), "{again:?}");
    }

    #[test]
    fn a_taken_path_is_a_conflict() {
        let m = plan(
            "intent",
            [("intent/what/f.md", FEATURE), ("intent/features/f.md", "")],
        );
        assert_eq!(m.conflicts, ["intent/features/f.md".into()] as [RelPath; 1]);
        assert!(m.moves.is_empty());
    }
}
