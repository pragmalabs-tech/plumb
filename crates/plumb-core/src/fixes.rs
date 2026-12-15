//! The fix guide (`docs/fix-guide.md`), built in: for each lint code, a one-line fix and a
//! prompt for Claude. The CLI and the app both use it, so advice is the same everywhere
//! (RULE-FIX-SUGGESTED).

use std::sync::OnceLock;

use crate::model::{Code, EdgeKind, Graph, Issue, NodeKind};

const GUIDE: &str = include_str!("../../../docs/fix-guide.md");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    pub code: Code,
    /// The **Fix:** line.
    pub one_line: String,
    /// The prompt template, with `{{…}}` placeholders.
    pub prompt: String,
}

#[derive(Debug, Clone, Default)]
pub struct Guide {
    /// The "Rules for every fix" block, substituted for `{{rules}}`.
    pub rules: String,
    /// The "Ideas for a goal" prompt, with `{{goal}}`, `{{brief}}`, `{{files}}` and `{{rules}}`.
    pub ideas: String,
    pub fixes: Vec<Fix>,
}

impl Guide {
    pub fn get(&self, code: Code) -> Option<&Fix> {
        self.fixes.iter().find(|f| f.code == code)
    }
}

/// The built-in guide, parsed once.
pub fn guide() -> &'static Guide {
    static G: OnceLock<Guide> = OnceLock::new();
    G.get_or_init(|| parse(GUIDE))
}

/// Reads `## <code>` sections: the `**Fix:**` line and the first ```` ```text ```` block.
pub fn parse(text: &str) -> Guide {
    let mut guide = Guide::default();
    let mut section = String::new();
    let mut fence: Option<String> = None;
    let mut one_line = String::new();
    let mut prompt: Option<String> = None;
    let flush =
        |section: &str, one_line: &mut String, prompt: &mut Option<String>, guide: &mut Guide| {
            if let Some(code) = Code::parse(section) {
                guide.fixes.push(Fix {
                    code,
                    one_line: std::mem::take(one_line),
                    prompt: prompt.take().unwrap_or_default(),
                });
            }
            one_line.clear();
            *prompt = None;
        };
    for line in text.lines() {
        if let Some(buf) = fence.as_mut() {
            if line.starts_with("```") {
                let body = fence.take().unwrap_or_default();
                if section.eq_ignore_ascii_case("rules for every fix") && guide.rules.is_empty() {
                    guide.rules = body.trim_end().to_owned();
                } else if section.eq_ignore_ascii_case("ideas for a goal") && guide.ideas.is_empty()
                {
                    guide.ideas = body.trim_end().to_owned();
                } else if prompt.is_none() {
                    prompt = Some(body.trim_end().to_owned());
                }
            } else {
                buf.push_str(line);
                buf.push('\n');
            }
            continue;
        }
        if let Some(h) = line.strip_prefix("## ") {
            flush(&section, &mut one_line, &mut prompt, &mut guide);
            section = h.trim().to_owned();
        } else if line.starts_with("```text") {
            fence = Some(String::new());
        } else if let Some(rest) = line.strip_prefix("**Fix:**") {
            one_line = rest.trim().to_owned();
        }
    }
    flush(&section, &mut one_line, &mut prompt, &mut guide);
    guide
}

/// The files that go with a prompt: the issue's file, the files of its IDs, and the rules
/// file when a rule is involved (v1-scope, Fix tab).
pub fn context_files(issue: &Issue, graph: &Graph) -> Vec<String> {
    let mut files = vec![issue.file.to_string()];
    let mut rule_involved = false;
    for id in &issue.ids {
        if let Some(n) = graph.node(id) {
            if !files.iter().any(|f| *f == *n.file) {
                files.push(n.file.to_string());
            }
            rule_involved |= n.kind == NodeKind::Rule
                || graph
                    .edges
                    .iter()
                    .any(|e| e.from == *id && e.kind == EdgeKind::Follows);
        }
    }
    if rule_involved
        && let Some(rules) = graph.nodes.iter().find(|n| n.kind == NodeKind::Rule)
        && !files.iter().any(|f| *f == *rules.file)
    {
        files.push(rules.file.to_string());
    }
    files
}

/// The prompt for one issue, with every placeholder filled.
pub fn prompt(issue: &Issue, graph: &Graph) -> Option<String> {
    let g = guide();
    let fix = g.get(issue.code)?;
    let files = context_files(issue, graph)
        .iter()
        .map(|f| format!("@{f}"))
        .collect::<Vec<_>>()
        .join(" ");
    let id = issue.ids.first().map_or("", |s| s);
    let other = issue.ids.get(1).map_or("", |s| s);
    Some(
        fix.prompt
            .replace("{{id}}", id)
            .replace("{{other}}", other)
            .replace("{{file}}", &issue.file)
            .replace("{{line}}", &issue.pos.line.to_string())
            .replace("{{message}}", &issue.message)
            .replace("{{files}}", &files)
            .replace("{{rules}}", &g.rules),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_has_a_fix_and_a_prompt() {
        let g = guide();
        for code in Code::ALL {
            let fix = g
                .get(code)
                .unwrap_or_else(|| panic!("no section for {}", code.as_str()));
            assert!(
                !fix.one_line.is_empty(),
                "{} has no Fix: line",
                code.as_str()
            );
            assert!(!fix.prompt.is_empty(), "{} has no prompt", code.as_str());
        }
        assert!(g.rules.contains("intent/"));
    }

    /// GUIDE-4: every prompt carries the writing rules.
    #[test]
    fn every_prompt_ends_with_the_rules() {
        for fix in &guide().fixes {
            assert!(
                fix.prompt.trim_end().ends_with("{{rules}}"),
                "{} prompt must end with {{{{rules}}}}",
                fix.code.as_str()
            );
        }
    }
}

/// The first line of a file that `plumb agent-rules --write` keeps, so it never replaces a
/// file someone wrote by hand (AGENT-2).
pub const AGENT_RULES_MARK: &str =
    "<!-- Written by `plumb agent-rules --write`. Run it again to update; don't edit by hand. -->";

/// The format's rules for agents (AGENT-1): the steps for building a spec, and the rules every
/// fix prompt ends with, word for word. `root` is the intent folder, such as `intent`.
pub fn agent_rules(root: &str) -> String {
    let rules = &guide().rules;
    format!(
        "{AGENT_RULES_MARK}

# Intent rules for agents

`{root}/` holds this product's intent in the intent format: the vision and its missions, in order of importance, in `{root}/vision.md`, goals in `{root}/goals/`, features and their specs in `{root}/features/`, rules in `{root}/_foundation/rules.md`, status in the ledger `{root}/_foundation/status.md`. Plumb reads these files; `plumb` is its command line.

## When building a spec

1. Before writing code, find the spec the work makes true in `{root}/features/` (`plumb show <ID>` prints one with its links).
2. If there is none, add it to the right feature under `## Specs` first, with the next free number (`plumb next-id <PREFIX>`) and a `Done when:` line.
3. Run `plumb lint` before each commit and fix the errors it reports.
4. End each commit message with one trailer line per spec it makes true, such as `Spec: CHECKOUT-5`.

## When fixing an issue in `{root}/`

{rules}
"
    )
}

#[cfg(test)]
mod agent_rules_tests {
    use super::{AGENT_RULES_MARK, agent_rules, guide};

    #[test]
    fn has_the_fix_rules_word_for_word_and_the_steps() {
        let text = agent_rules("intent");
        assert!(text.starts_with(AGENT_RULES_MARK));
        assert!(!guide().rules.is_empty());
        assert!(text.contains(&guide().rules));
        for step in [
            "find the spec",
            "next free number",
            "plumb lint",
            "Spec: CHECKOUT-5",
        ] {
            assert!(text.contains(step), "missing {step}");
        }
    }
}

/// The issue a Fix with Claude session was opened for, if it is still reported (AGENT-3):
/// same code, file and IDs, not ignored. Lines can move as the file is edited, so they
/// aren't compared.
pub fn still_reported<'a>(g: &'a Graph, code: Code, file: &str, ids: &[&str]) -> Option<&'a Issue> {
    g.issues.iter().find(|i| {
        !i.ignored
            && i.code == code
            && *i.file == *file
            && i.ids.len() == ids.len()
            && i.ids.iter().zip(ids).all(|(a, b)| **a == **b)
    })
}
