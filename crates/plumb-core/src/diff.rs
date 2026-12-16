//! `plumb diff A..B` (STEER-2): what changed in the intent between two versions, for the owner
//! to read before any code. Pure: it compares two workspaces; reading git is the caller's job.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::Workspace;
use crate::file::FileKind;
use crate::md::Md;
use crate::model::{EdgeKind, Graph, Node, NodeData, SpecData};

/// One spec, decision or file that changed, with the lines that say how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    /// `file:line` in the new version, or in the old one for a spec that is gone.
    pub at: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diff {
    pub added: Vec<Entry>,
    pub changed: Vec<Entry>,
    pub retired: Vec<Entry>,
    /// Specs that are simply gone. The writing rules say to retire them instead, so they are
    /// listed apart rather than left out.
    pub removed: Vec<Entry>,
    pub status: Vec<Entry>,
    pub decisions: Vec<Entry>,
    pub notes: Vec<Entry>,
}

impl Diff {
    pub fn is_empty(&self) -> bool {
        self.groups().iter().all(|(_, e)| e.is_empty())
    }

    /// The groups in reading order, with their headings.
    pub fn groups(&self) -> [(&'static str, &[Entry]); 7] {
        [
            ("Added", &self.added),
            ("Changed", &self.changed),
            ("Retired", &self.retired),
            ("Removed without retiring", &self.removed),
            ("Status", &self.status),
            ("Decisions", &self.decisions),
            ("Notes", &self.notes),
        ]
    }
}

/// Every spec by ID. The first definition wins, as everywhere else (format-spec §11.11).
fn specs(g: &Graph) -> BTreeMap<&str, (&Node, &SpecData)> {
    let mut out = BTreeMap::new();
    for n in &g.nodes {
        if let NodeData::Spec(s) = &n.data {
            out.entry(&*n.id).or_insert((n, s));
        }
    }
    out
}

fn at(n: &Node) -> String {
    format!("{}:{}", n.file, n.span.map_or(1, |s| s.line))
}

fn is_retired(s: &SpecData) -> bool {
    s.retired || &*s.status == "retired"
}

/// A spec's text and fields by name, as a person reads them. `Retired` has its own group.
fn fields(ws: &Workspace, n: &Node, s: &SpecData) -> Vec<(String, String)> {
    let mut out = vec![
        ("Text".to_owned(), s.text.clone()),
        (
            "Done when".to_owned(),
            s.done_when.clone().unwrap_or_default(),
        ),
        (
            "Checked by".to_owned(),
            s.checks
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", "),
        ),
        (
            "Milestone".to_owned(),
            s.milestone.clone().unwrap_or_default(),
        ),
        ("Feature".to_owned(), s.feature.to_string()),
    ];
    let seen_by = ws
        .file(&n.file)
        .and_then(|f| f.facts.whats.iter().find(|w| w.id == n.id))
        .and_then(|w| w.seen_by.clone());
    out.push(("Seen by".to_owned(), seen_by.unwrap_or_default()));
    for (kind, name) in [
        (EdgeKind::Clashes, "Clashes"),
        (EdgeKind::Needs, "Needs"),
        (EdgeKind::Follows, "Follows"),
        (EdgeKind::Design, "Design"),
        (EdgeKind::Decided, "Decided by"),
    ] {
        let to: Vec<&str> = ws
            .graph()
            .edges
            .iter()
            .filter(|e| e.kind == kind && e.from == n.id)
            .map(|e| &*e.to)
            .collect();
        out.push((name.to_owned(), to.join(", ")));
    }
    for (k, v) in &s.fields {
        if !k.eq_ignore_ascii_case("retired") {
            out.push((k.clone(), v.clone()));
        }
    }
    out
}

fn retired_why(s: &SpecData) -> Vec<String> {
    s.fields
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("retired"))
        .map(|(_, v)| v.clone())
        .collect()
}

/// The lines under `## Notes`, without blank ones.
fn note_lines(text: &str) -> Vec<&str> {
    Md::parse(text)
        .section(text, "notes")
        .map(|(_, b)| b.lines().map(str::trim).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default()
}

/// One part of a spec that changed. Empty where it wasn't there.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Field {
    /// `Text`, or the field's name.
    pub name: String,
    pub before: String,
    pub now: String,
}

/// What changed in one spec: its text and each of its fields.
fn changed(
    (old, on, os): (&Workspace, &Node, &SpecData),
    (new, n, s): (&Workspace, &Node, &SpecData),
) -> Vec<Field> {
    let mut before: BTreeMap<String, String> = fields(old, on, os).into_iter().collect();
    let mut out = Vec::new();
    for (name, now) in fields(new, n, s) {
        let before = before.remove(&name).unwrap_or_default();
        if before != now {
            out.push(Field { name, before, now });
        }
    }
    out.extend(before.into_iter().map(|(name, before)| Field {
        name,
        before,
        now: String::new(),
    }));
    out
}

/// Every spec of a feature that isn't as it was, with each part of it that changed (SHAPE-3). A
/// spec that is new has nothing before, and one that is gone or retired has nothing now.
pub fn changed_specs(old: &Workspace, new: &Workspace, feature: &str) -> Vec<(String, Vec<Field>)> {
    let (was, is) = (specs(old.graph()), specs(new.graph()));
    let text = |before: &str, now: &str| {
        vec![Field {
            name: "Text".to_owned(),
            before: before.to_owned(),
            now: now.to_owned(),
        }]
    };
    let mut out: Vec<(u32, String, Vec<Field>)> = Vec::new();
    let line = |n: &Node| n.span.map_or(0, |s| s.line);
    for (id, (n, s)) in &is {
        if *s.feature != *feature {
            continue;
        }
        let fields = match (was.get(id), is_retired(s)) {
            (Some((_, os)), true) if !is_retired(os) => text(&os.text, ""),
            (_, true) => continue,
            (Some((on, os)), false) => changed((old, on, os), (new, n, s)),
            (None, false) => text("", &s.text),
        };
        if !fields.is_empty() {
            out.push((line(n), (*id).to_owned(), fields));
        }
    }
    for (id, (n, s)) in &was {
        if *s.feature == *feature && !is.contains_key(id) && !is_retired(s) {
            out.push((line(n), (*id).to_owned(), text(&s.text, "")));
        }
    }
    out.sort();
    out.into_iter().map(|(_, id, f)| (id, f)).collect()
}

/// What changed from `old` to `new`, each group in file order.
pub fn diff(old: &Workspace, new: &Workspace) -> Diff {
    let mut d = Diff::default();
    let (was, is) = (specs(old.graph()), specs(new.graph()));

    for n in &new.graph().nodes {
        let NodeData::Spec(s) = &n.data else {
            continue;
        };
        if !is
            .get(&*n.id)
            .is_some_and(|(first, _)| std::ptr::eq(*first, n))
        {
            continue; // a duplicate: lint reports it
        }
        let entry = |lines| Entry {
            id: n.id.to_string(),
            at: at(n),
            lines,
        };
        let Some((on, os)) = was.get(&*n.id) else {
            if is_retired(s) {
                d.retired.push(entry(retired_why(s)));
                continue;
            }
            let mut lines = vec![s.text.clone()];
            if let Some(w) = &s.done_when {
                lines.push(format!("Done when: {w}"));
            }
            lines.push(format!("Status: {}", s.status));
            d.added.push(entry(lines));
            continue;
        };
        if is_retired(s) && !is_retired(os) {
            d.retired.push(entry(retired_why(s)));
            continue;
        }
        let mut lines = Vec::new();
        for f in changed((old, on, os), (new, n, s)) {
            lines.push(format!("{}:", f.name));
            if !f.before.is_empty() {
                lines.push(format!("  - {}", f.before));
            }
            if !f.now.is_empty() {
                lines.push(format!("  + {}", f.now));
            }
        }
        if is_retired(os) && !is_retired(s) {
            lines.push("No longer retired".to_owned());
        }
        if !lines.is_empty() {
            d.changed.push(entry(lines));
        }
        if s.status != os.status {
            let proof = if s.evidence.is_empty() {
                String::new()
            } else {
                format!(" ({})", s.evidence.join(", "))
            };
            d.status
                .push(entry(vec![format!("{} → {}{proof}", os.status, s.status)]));
        }
    }
    for n in &old.graph().nodes {
        if let NodeData::Spec(s) = &n.data
            && !is.contains_key(&*n.id)
        {
            d.removed.push(Entry {
                id: n.id.to_string(),
                at: at(n),
                lines: vec![s.text.clone()],
            });
        }
    }

    for n in &new.graph().nodes {
        let NodeData::Decision(now) = &n.data else {
            continue;
        };
        let then = old.graph().node(&n.id).and_then(|o| match &o.data {
            NodeData::Decision(x) => Some(x),
            _ => None,
        });
        let first_line = |c: &Option<String>| {
            c.as_deref()
                .and_then(|c| c.lines().next())
                .unwrap_or("open")
                .to_owned()
        };
        let mut lines = vec![n.title.clone().unwrap_or_default()];
        match then {
            Some(x) if x.choice == now.choice => continue,
            Some(x) => {
                lines.push(format!("  - {}", first_line(&x.choice)));
                lines.push(format!("  + {}", first_line(&now.choice)));
            }
            None => lines.push(format!("Choice: {}", first_line(&now.choice))),
        }
        d.decisions.push(Entry {
            id: n.id.to_string(),
            at: at(n),
            lines,
        });
    }

    for f in new.files() {
        if !matches!(f.kind, FileKind::Goal | FileKind::Feature) {
            continue;
        }
        let then: BTreeSet<&str> = old
            .text(&f.path)
            .map(note_lines)
            .unwrap_or_default()
            .into_iter()
            .collect();
        let lines: Vec<String> = new
            .text(&f.path)
            .map(note_lines)
            .unwrap_or_default()
            .into_iter()
            .filter(|l| !then.contains(l))
            .map(|l| format!("+ {l}"))
            .collect();
        if !lines.is_empty() {
            d.notes.push(Entry {
                id: f
                    .nodes
                    .first()
                    .map_or_else(|| f.path.to_string(), |n| n.id.to_string()),
                at: f.path.to_string(),
                lines,
            });
        }
    }
    d
}

/// The text `plumb diff` prints: a count line, then each group that has entries.
pub fn to_text(d: &Diff, from: &str, to: &str) -> String {
    let mut out = String::new();
    if d.is_empty() {
        let _ = writeln!(out, "{from}..{to}: nothing changed in the intent.");
        return out;
    }
    let counts: Vec<String> = d
        .groups()
        .iter()
        .filter(|(_, e)| !e.is_empty())
        .map(|(name, e)| format!("{} {}", e.len(), name.to_lowercase()))
        .collect();
    let _ = writeln!(out, "{from}..{to}: {}", counts.join(" · "));
    for (name, entries) in d.groups() {
        if entries.is_empty() {
            continue;
        }
        let _ = writeln!(out, "\n{name}");
        for e in entries {
            let _ = writeln!(out, "  {}  {}", e.id, e.at);
            for l in &e.lines {
                let _ = writeln!(out, "    {l}");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEDGER: &str = "# L\n\n| Spec | Status | Since | Evidence |\n|---|---|---|---|\n| F-1 | agreed | 2026-01-01 | review PR #2 |\n";

    fn feature(specs: &str, notes: &str) -> String {
        format!(
            "---\nid: F\ngoals: [G]\n---\n\n# F\n\nX.\n\n## Specs\n\n{specs}\n## Notes\n\n{notes}\n"
        )
    }

    fn ws(f: &str, ledger: &str, extra: &[(&str, &str)]) -> Workspace {
        let mut files = vec![
            ("intent/features/f.md", f),
            ("intent/_foundation/status.md", ledger),
        ];
        files.extend_from_slice(extra);
        Workspace::in_memory(&files)
    }

    #[test]
    fn every_kind_of_change_is_listed_once() {
        let old = feature(
            "- **F-1** Pay.\n  - Done when: a.\n- **F-2** Ship.\n- **F-3** Gone.\n- **F-4** Same.\n",
            "Old note.",
        );
        let new = feature(
            "- **F-1** Pay fast.\n  - Done when: a.\n  - Needs: F-4\n- **F-4** Same.\n- **F-5** New.\n  - Done when: b.\n\n## Retired\n\n- **F-2** Ship.\n  - Retired: 2026-01-02, not needed.\n",
            "Old note.\nNew note.",
        );
        let ledger = format!("{LEDGER}| F-1 | built | 2026-01-03 | PR #3 |\n");
        let dec = "---\nid: DEC-X\n---\n\n# Pick\n\n## Choice\n\nA.\n";
        let d = diff(
            &ws(&old, LEDGER, &[]),
            &ws(&new, &ledger, &[("intent/decisions/x.md", dec)]),
        );
        let ids = |e: &[Entry]| e.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&d.added), ["F-5"]);
        assert_eq!(ids(&d.changed), ["F-1"]);
        assert_eq!(
            d.changed[0].lines,
            ["Text:", "  - Pay.", "  + Pay fast.", "Needs:", "  + F-4"]
        );
        assert_eq!(ids(&d.retired), ["F-2"]);
        assert_eq!(d.retired[0].lines, ["2026-01-02, not needed."]);
        assert_eq!(ids(&d.removed), ["F-3"]);
        assert_eq!(d.status[0].lines, ["agreed → built (PR #3)"]);
        assert_eq!(d.decisions[0].lines, ["Pick", "Choice: A."]);
        assert_eq!(d.notes[0].lines, ["+ New note."]);
    }

    /// SHAPE-3.
    #[test]
    fn a_changed_spec_gives_both_texts() {
        let old = feature(
            "- **F-1** Pay.\n  - Done when: paid.\n- **F-2** Go.\n",
            "N.",
        );
        let new = feature(
            "- **F-1** Pay fast.\n  - Done when: paid.\n- **F-2** Go.\n",
            "N.",
        );
        let all = changed_specs(&ws(&old, LEDGER, &[]), &ws(&new, LEDGER, &[]), "F");
        let field = Field {
            name: "Text".into(),
            before: "Pay.".into(),
            now: "Pay fast.".into(),
        };
        assert_eq!(all, [("F-1".to_owned(), vec![field])]);
    }

    #[test]
    fn the_same_version_twice_is_empty() {
        let f = feature("- **F-1** Pay.\n", "N.");
        let d = diff(&ws(&f, LEDGER, &[]), &ws(&f, LEDGER, &[]));
        assert!(d.is_empty(), "{d:?}");
        assert_eq!(
            to_text(&d, "a", "b"),
            "a..b: nothing changed in the intent.\n"
        );
    }
}
