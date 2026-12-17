//! What each agent is told.

use std::collections::BTreeMap;

use plumb_core::model::{Node, NodeData, Stage};
use plumb_core::stage::Ready;
use plumb_core::{Graph, Workspace};
use serde_json::{Value, json};

use crate::agent::Agent;
use crate::check::Checked;
use crate::shape::Talk;
use crate::store::{self, Hold, Run};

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
pub fn master(
    ws: &Workspace,
    g: &Graph,
    look: &[Ready],
    holds: &BTreeMap<String, Hold>,
    agent: &Agent,
) -> String {
    let done = store::done(g);
    // Held until now, and something is done since that it may have waited for (DESK-8).
    let held = |id: &str| {
        holds.get(id).filter(|h| !h.lifted).map(|h| {
            let new: Vec<&str> = done.difference(&h.done).map(String::as_str).collect();
            format!(
                "   You hold it now, because: {}\n   Done since then: {}. Look again: clear it, or hold it with the reason as it is now.\n",
                h.why,
                new.join(", ")
            )
        })
    };
    let file = |id: &str| g.node(id).map_or("", |n| &*n.file);
    let mut p = format!(
        "You are the Master. Plumb is about to build the features below, one at a time, in this order. Its own rules have passed: the specs are agreed, and everything each feature needs is done. Say for each one whether to clear it or hold it.

# Ready, in order

{}
",
        look.iter()
            .enumerate()
            .map(|(i, r)| {
                let line = format!("{}. {}, “{}”: `{}`\n", i + 1, r.id, r.title, file(&r.id));
                line + &held(&r.id).unwrap_or_default()
            })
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
- A hold stays until the owner lifts it or another feature is done, so don't hold for a doubt, for style, or for how it will be built.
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

/// The Shaper is told everything each time: its session can be gone, and the files can have
/// changed since.
pub fn shaper(ws: &Workspace, run: &Run, talk: &Talk, agent: &Agent) -> String {
    let root = &ws.config().root;
    let mut p = "You are the Shaper. You talk with the owner of this product until an idea is decided, and write down what is decided as specs. The owner decides what and why. Others build it later, and they decide how.

# What you talk about

"
    .to_owned();
    if let Some(i) = &talk.idea {
        let said = ws.graph().node(i).and_then(|n| match &n.data {
            NodeData::Idea(d) => Some((&n.file, &d.said)),
            _ => None,
        });
        if let Some((file, said)) = said {
            p += &format!("The idea {i}, in the owner's own words, from `{file}`:\n\n{said}\n\n");
        }
    }
    let only = match (&talk.feature, &talk.file) {
        (Some(id), Some(file)) => {
            p += &format!(
                "The feature {id}, in `{file}`. Read it first. It's as the owner has it now.\n"
            );
            if talk.reopened {
                p += "Its specs were agreed before, and some may be built. The owner wants to change it. Change only what that takes.\n";
            }
            format!("`{file}`")
        }
        _ => {
            p += &format!(
                "It has no feature yet. Make one now: one new file, `{root}/features/NAME.md`, with at least one spec. Always a new one: when it builds on a feature that is there, name that in `needs:`.\n"
            );
            format!("the new file in `{root}/features/`")
        }
    };
    if talk.said.len() > 1 {
        p += "\n# What was said so far\n\n";
        for s in &talk.said {
            let who = if s.by_owner { "The owner" } else { "You" };
            p += &format!("{who}: {}\n\n", s.words.trim());
        }
    }
    p += &format!("\n# What to answer now\n\n{}\n", run.tell.join("\n\n"));
    p += &format!(
        "
# How you write

- Read `{root}/vision.md`, the goals in `{root}/goals/`, the features it touches and `{root}/_foundation/rules.md` first.
- You can change only {only}. Anything else you change is put back, and you can't commit.
- A feature looks like this:

```
---
id: SHORT-NAME
goals: [A-GOAL]
needs: [ANOTHER-FEATURE]
---

# What it's called

One sentence that says what people get.

## Purpose

Why it's worth having.

## Specs

- **SHORT-NAME-1** One thing that is true for a person who uses it.
  - Done when: what someone can see that proves it.
  - Checked by: test a_name_for_the_test
```

- `goals:` names at least one goal that is there. `needs:` only names features that must be done first, and is left out when there are none.
- Every spec has a `Done when:` and a `Checked by:`. A check is `test NAME`, `command LINE`, `shot NAME` or `hand: WHO`, and NAME is one word. A person is the last resort.
- A spec says what people get, never how it's built. Two specs are better than one with an “and”. Write as few as the idea needs, in plain words.
- Change a spec in place and keep its number. A new one takes the next free number in the file and in `{root}/_foundation/status.md`; a number is never used twice. One that was agreed and shouldn't be true any more goes under `## Retired` with a line `  - Retired: DATE, why`.
- Never write a status in the file.

# How you talk

- Write what you can now, from what was said. Then, if something is still open, ask.
- Ask only about what or why, when two answers would give the owner a different product. Never ask how to build it, about names of files or tools, or what the files already say.
- Ask one question, the one that decides the most. Give two to four choices that the owner can tell apart, each with what it means for the people who use it, and say which you recommend and why. They can also answer in their own words.
- When they have answered, change the specs to say it. Don't leave it only in the talk.
- If the idea serves none of the goals, write nothing, and ask which goal it should serve or whether to drop it.
- `says` is one or two plain sentences to the owner: what you wrote or changed, or the answer to what they asked.
- `changes` has every spec that is different from how you found it, with one sentence that says why, such as “You said totals must stay easy to read.”
- Leave `question` out when nothing is open. The owner then agrees the specs, or says what should be different.
"
    );
    if !agent.says.is_empty() {
        p += &format!("\n# From this repo\n\n{}\n", agent.says);
    }
    p
}

pub fn shaper_answer() -> Value {
    json!({
        "type": "object",
        "properties": {
            "feature": {"type": "string", "description": "The ID of the feature you wrote"},
            "says": {"type": "string", "description": "One or two sentences to the owner"},
            "changes": {"type": "array", "items": {
                "type": "object",
                "properties": {
                    "spec": {"type": "string"},
                    "why": {"type": "string"}
                },
                "required": ["spec", "why"],
                "additionalProperties": false
            }},
            "question": {
                "type": "object",
                "properties": {
                    "question": {"type": "string"},
                    "choices": {"type": "array", "minItems": 2, "maxItems": 4, "items": {
                        "type": "object",
                        "properties": {
                            "label": {"type": "string", "description": "The answer, in a few words"},
                            "note": {"type": "string", "description": "What it means for people"}
                        },
                        "required": ["label", "note"],
                        "additionalProperties": false
                    }},
                    "recommended": {"type": "integer", "description": "The number of the choice you would take, from 1"},
                    "why": {"type": "string", "description": "Why you would take it"}
                },
                "required": ["question", "choices", "recommended", "why"],
                "additionalProperties": false
            }
        },
        "required": ["says", "changes"],
        "additionalProperties": false
    })
}
