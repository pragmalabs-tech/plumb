//! What each agent is told.

use plumb_core::Workspace;
use plumb_core::model::{Node, NodeData};
use serde_json::{Value, json};

use crate::agent::Agent;
use crate::check::Checked;
use crate::store::Run;

/// Every spec of a feature that isn't built yet, as written.
pub fn specs<'a>(ws: &'a Workspace, feature: &str) -> Vec<(&'a Node, &'a str)> {
    let order = ws.status_order();
    let at = |s: &str| order.iter().position(|o| o == s);
    let built = at("built").unwrap_or(2);
    ws.graph()
        .nodes
        .iter()
        .filter_map(|n| {
            let NodeData::Spec(s) = &n.data else {
                return None;
            };
            let open = &*s.feature == feature
                && !s.retired
                && &*s.status != "retired"
                && at(&s.status).unwrap_or(0) < built;
            let text = ws.text(&n.file)?.get(n.span?.range())?.trim_end();
            open.then_some((n, text))
        })
        .collect()
}

pub fn builder(ws: &Workspace, run: &Run, agent: &Agent) -> String {
    let file = ws.graph().node(&run.feature).map_or("", |n| &*n.file);
    let list: String = specs(ws, &run.feature)
        .iter()
        .map(|(_, t)| format!("{t}\n"))
        .collect();
    let mut p = format!(
        "You are the Builder. Build the feature {id}, “{title}”, until every spec below is true.

# The specs

From `{file}`. Read that file first, with the rules and decisions it names.

{list}
# How you work

- You are alone in your own copy of the repo, on the branch `{branch}`. Nobody is watching, so nobody can approve anything for you.
- The owner decides what and why; you decide how. Follow the repo's own instructions and style.
- Build nothing that no spec asks for.
- Each spec says how it is checked. Write that test, with that exact name, and make it prove the whole `Done when`, not only part of it. Someone who hasn't seen your reasons will judge that.
- Commit as you go, in small commits, each with a `Spec: ID` line for every spec it makes true. Only what is committed is handed over.
- Never change an agreed spec, its `Checked by` or the ledger: a branch that does is refused. Plumb adds the ledger rows when the owner accepts, whatever the repo's instructions say. Never push.

# When to stop and ask

Ask only when a what or a why is missing, so that two good builders could build different things and the owner would care which. Give the question in plain words, what you suggest, and the spec it belongs to. The owner's answer goes into the spec, and you go on from there. Never ask about a how: choose, and go on.

End with outcome `done` when every spec is true and committed, or `question`.
",
        id = run.feature,
        title = run.title,
        branch = run.branch(),
    );
    if !agent.says.is_empty() {
        p += &format!("\n# From this repo\n\n{}\n", agent.says);
    }
    if !run.words.is_empty() {
        // Said each time, not only once: the owner's words are part of what is wanted now.
        p += "\n# What the owner said when they sent it back\n\nThis is what they want different, in their own words. The last is the newest.\n\n";
        p += &run.words.join("\n\n---\n\n");
        p += "\n";
    }
    if !run.tell.is_empty() {
        p += "\n# Since you started\n\nThis feature is already begun. See `git log` and `git status` for what is there, and go on from it.\n\n";
        p += &run.tell.join("\n\n");
        p += "\n";
    }
    p
}

/// The Validator is told the specs, the change and the results. Not who built it, what they
/// said or why (VERIFY-2).
pub fn validator(specs: &[(&Node, &str)], results: &[Checked], agent: &Agent) -> String {
    let mut p = "You are the Validator. Someone built the specs below and every check passed. Say for each spec whether its checks really prove its `Done when`.

# Where things are

- `repo/` is the whole repo with the change in it.
- `change.diff` is the change alone.

# The specs, and how their checks went

"
    .to_owned();
    for (n, text) in specs {
        p += &format!("{text}\n");
        for r in results.iter().filter(|r| *r.spec == *n.id) {
            for k in &r.proofs {
                p += &format!("  → {}: {}. {}\n", k.check, k.outcome.as_str(), k.shows);
            }
        }
        p.push('\n');
    }
    p += "# How you judge

- Find each check in `repo/` and read it, and the code it runs. Don't trust a name.
- It proves the spec when it would fail if any part of the `Done when` were untrue. A check that passes whatever the code does, that tests a stand-in instead of the real thing, or that leaves out part of the `Done when`, doesn't.
- Where a person checks (`hand:`), judge only the other checks.
- Judge nothing else: not style, not how it was built, not what you would have done.
- `why` is one or two plain sentences for the owner. When it isn't proven, say what is missing and what would prove it.
";
    if !agent.says.is_empty() {
        p += &format!("\n# From this repo\n\n{}\n", agent.says);
    }
    p
}

pub fn validator_answer() -> Value {
    json!({
        "type": "object",
        "properties": {
            "specs": {"type": "array", "items": {
                "type": "object",
                "properties": {
                    "id": {"type": "string"},
                    "proven": {"type": "boolean"},
                    "why": {"type": "string"}
                },
                "required": ["id", "proven", "why"],
                "additionalProperties": false
            }}
        },
        "required": ["specs"],
        "additionalProperties": false
    })
}

/// What failed, for the Builder and for the owner.
pub fn failures(results: &[Checked]) -> String {
    let mut out = String::new();
    for r in results.iter().filter(|r| r.outcome().failed()) {
        out += &format!("{}\n", r.spec);
        for p in r.proofs.iter().filter(|p| p.outcome.failed()) {
            let shows = p.shows.replace('\n', "\n    ");
            out += &format!("  {}: {}\n    {shows}\n", p.check, p.outcome.as_str());
        }
        if let Some((false, why)) = &r.judged {
            out += &format!("  The checks pass but don't prove it: {why}\n");
        }
    }
    out
}

pub fn builder_answer() -> Value {
    json!({
        "type": "object",
        "properties": {
            "outcome": {"type": "string", "enum": ["done", "question"]},
            "spec": {"type": "string", "description": "The spec a question belongs to"},
            "question": {"type": "string"},
            "suggestion": {"type": "string", "description": "What you would choose, and why"}
        },
        "required": ["outcome"],
        "additionalProperties": false
    })
}
