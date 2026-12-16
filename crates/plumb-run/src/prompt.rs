//! What each agent is told.

use plumb_core::model::{Node, NodeData, Stage};
use plumb_core::stage::Ready;
use plumb_core::{Graph, Workspace};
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

/// The Master is told what Plumb would build and what else is going on. It reads the rest.
pub fn master(ws: &Workspace, g: &Graph, look: &[Ready], agent: &Agent) -> String {
    let file = |id: &str| g.node(id).map_or("", |n| &*n.file);
    let mut p = format!(
        "You are the Master. Plumb is about to build the features below, one at a time, in this order. Its own rules have passed: the specs are agreed, and everything each feature needs is done. Say for each one whether to clear it or hold it.

# Ready, in order

{}
",
        look.iter()
            .enumerate()
            .map(|(i, r)| format!("{}. {}, “{}”: `{}`\n", i + 1, r.id, r.title, file(&r.id)))
            .collect::<String>()
    );
    let others: String = g
        .nodes
        .iter()
        .filter(|n| !look.iter().any(|r| r.id == n.id))
        .filter_map(|n| {
            let NodeData::Feature(f) = &n.data else {
                return None;
            };
            let name = format!("- {}, {}: `{}`", n.id, f.stage.as_str(), n.file);
            let waits = f
                .waits_for
                .iter()
                .map(|w| format!("\n  {}: {}", w.id, w.why));
            (f.stage != Stage::Done).then(|| format!("{name}{}\n", waits.collect::<String>()))
        })
        .collect();
    if !others.is_empty() {
        p += &format!("# Not finished, and not for you to judge\n\n{others}\n");
    }
    p += &format!(
        "# How you judge

- Read the file of each ready feature, the specs it touches, and `{root}/vision.md`. You are in a copy of the repo.
- Hold a feature only for what Plumb's rules can't see: it changes the same screen or the same thing as another unfinished feature, another one makes it pointless, or building it now works against the vision.
- When two are in each other's way, hold only the one that should wait.
- A hold stays until the owner lifts it, so don't hold for a doubt, for style, or for how it will be built.
- You can only hold. Clearing a feature that isn't in the first list changes nothing.
- `why` is one or two plain sentences for the owner. For a hold, name the other feature or the part of the vision, and what would go wrong.
",
        root = ws.config().root
    );
    if !agent.says.is_empty() {
        p += &format!("\n# From this repo\n\n{}\n", agent.says);
    }
    p
}

pub fn master_answer() -> Value {
    json!({
        "type": "object",
        "properties": {
            "features": {"type": "array", "items": {
                "type": "object",
                "properties": {
                    "id": {"type": "string"},
                    "clear": {"type": "boolean", "description": "false holds it"},
                    "why": {"type": "string"}
                },
                "required": ["id", "clear", "why"],
                "additionalProperties": false
            }}
        },
        "required": ["features"],
        "additionalProperties": false
    })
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
                let shows = match k.picture.as_ref().and_then(|f| f.file_name()) {
                    Some(f) => format!("The picture is `pictures/{}`.", f.to_string_lossy()),
                    None => k.shows.clone(),
                };
                p += &format!("  → {}: {}. {shows}\n", k.check, k.outcome.as_str());
            }
        }
        p.push('\n');
    }
    p += "# How you judge

- Find each check in `repo/` and read it, and the code it runs. Don't trust a name.
- It proves the spec when it would fail if any part of the `Done when` were untrue. A check that passes whatever the code does, that tests a stand-in instead of the real thing, or that leaves out part of the `Done when`, doesn't.
- A `shot` only says that a picture was taken. Open each picture with Read and look at it: it proves the spec when you can see in it what the `Done when` says should be seen. Text cut off, things on top of each other or an empty screen don't prove it. How the picture was set up is in `repo/`, so see that it shows the real app and not a made-up screen.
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
