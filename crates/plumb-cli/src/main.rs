//! `plumb`: check intent from the command line or CI (intent/features/cli.md, fix-guide.md).
//!
//! Exit codes (format-spec §11.14): 0 no unignored errors, 1 errors, 2 usage or I/O failure.

mod factory;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use plumb_core::fixes;
use plumb_core::model::NodeData;
use plumb_core::{Graph, Issue, Node, Severity, Workspace};
use plumb_run::git;

const USAGE: &str = "\
plumb: check a repo's intent files

Usage:
  plumb lint    [PATH] [--json]   list every issue, each with a suggested fix
  plumb graph   [PATH] --json     print the whole model
  plumb show    <ID> [PATH]       a node, its fields and its links both ways
  plumb status  <ID> [PATH]       status, since when, and evidence
  plumb plan    [PATH]            specs by milestone, with their status, then the
                                  ideas waiting
  plumb next    [PATH]            features ready to build, in order and why, then
                                  what the others wait for
  plumb run     [FEATURE] [PATH]  an agent builds the first feature that is ready, or
                                  the one named, in its own copy of the repo
  plumb runs    [PATH]            each run: its step, its time, and what it needs
  plumb stop    [FEATURE] [PATH]  end a run and keep its branch
  plumb lift    <FEATURE> [PATH]  lift the Master's hold on a feature
  plumb check   [ID] [PATH]       run the checks of a spec, a feature or everything:
                                  each spec's result, with its proof
  plumb answer  <FEATURE> <WORDS> [PATH]
                                  answer the Builder's question: your words go in
                                  the spec on main, then the build goes on
  plumb accept  <FEATURE> [PATH] [--yes]
                                  each spec with its proof; on your yes, merges it
                                  into main and records it. Never pushes
  plumb send-back <FEATURE> <WORDS> [PATH]
                                  back to the Builder, with your words as typed
  plumb diff    <A>..<B> [PATH]   specs added, changed and retired between two
                                  versions in git, status moves, decisions, notes
  plumb brief   <GOAL> [PATH] [--prompt]
                                  a goal: its metric, features, specs and issues;
                                  --prompt asks Claude for ideas toward it
  plumb fix     <FILE:LINE|ID> [PATH]
                                  a ready prompt for Claude for that issue
  plumb rehash  <RULE> [PATH]     record the current hash of a rule's source
  plumb next-id <PREFIX> [PATH]   the next free spec number
  plumb migrate [PATH]            bring an older repo to the current format:
                                  goals, features, specs and a vision to fill
                                  in (only files in intent/)
  plumb still   <CODE> <FILE> <IDS|-> [PATH]
                                  for a Claude Code Stop hook: asks Claude to
                                  keep going while that issue is still reported
  plumb agent-rules [PATH] [--write]
                                  the format's rules for coding agents; --write
                                  keeps them in intent/CLAUDE.md

PATH is the repo root (default: current folder).";

enum Cmd {
    Lint {
        path: PathBuf,
        json: bool,
    },
    Graph {
        path: PathBuf,
    },
    Show {
        id: String,
        path: PathBuf,
    },
    Status {
        id: String,
        path: PathBuf,
    },
    Plan {
        path: PathBuf,
    },
    Next {
        path: PathBuf,
    },
    Run {
        feature: Option<String>,
        path: PathBuf,
    },
    RunWorker {
        name: String,
        path: PathBuf,
    },
    Runs {
        path: PathBuf,
    },
    Stop {
        feature: Option<String>,
        path: PathBuf,
    },
    Lift {
        feature: String,
        path: PathBuf,
    },
    Check {
        id: Option<String>,
        path: PathBuf,
    },
    Answer {
        feature: String,
        words: String,
        path: PathBuf,
    },
    Accept {
        feature: String,
        path: PathBuf,
        yes: bool,
    },
    SendBack {
        feature: String,
        words: String,
        path: PathBuf,
    },
    Diff {
        range: String,
        path: PathBuf,
    },
    Brief {
        goal: String,
        path: PathBuf,
        prompt: bool,
    },
    Fix {
        target: String,
        path: PathBuf,
    },
    Rehash {
        rule: String,
        path: PathBuf,
    },
    NextId {
        prefix: String,
        path: PathBuf,
    },
    Migrate {
        path: PathBuf,
    },
    AgentRules {
        path: PathBuf,
        write: bool,
    },
    Still {
        code: String,
        file: String,
        ids: String,
        path: PathBuf,
    },
    Help,
    Version,
}

fn main() -> ExitCode {
    match parse_args().and_then(run) {
        Ok(code) => code,
        Err(msg) if msg.is_empty() => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("plumb: {msg}");
            ExitCode::from(2)
        }
    }
}

fn parse_args() -> Result<Cmd, String> {
    use lexopt::prelude::*;

    let mut parser = lexopt::Parser::from_env();
    let mut sub: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut json = false;
    let mut write = false;
    let mut prompt = false;
    let mut yes = false;

    while let Some(arg) = parser.next().map_err(|e| e.to_string())? {
        match arg {
            Long("json") => json = true,
            Long("write") => write = true,
            Long("prompt") => prompt = true,
            Long("yes") => yes = true,
            Short('h') | Long("help") => return Ok(Cmd::Help),
            Short('V') | Long("version") => return Ok(Cmd::Version),
            Value(v) => {
                let v = v.string().map_err(|e| e.to_string())?;
                if sub.is_none() {
                    sub = Some(v);
                } else {
                    positional.push(v);
                }
            }
            other => return Err(other.unexpected().to_string()),
        }
    }

    let mut pos = positional.into_iter();
    let path = |p: Option<String>| PathBuf::from(p.unwrap_or_else(|| ".".into()));
    let mut arg = |what: &str| pos.next().ok_or(format!("{what} is missing\n\n{USAGE}"));
    let cmd = match sub.as_deref() {
        None => Cmd::Help,
        Some("lint") => Cmd::Lint {
            path: path(arg("").ok()),
            json,
        },
        Some("graph") if json => Cmd::Graph {
            path: path(arg("").ok()),
        },
        Some("graph") => return Err("graph needs --json".into()),
        Some("show") => Cmd::Show {
            id: arg("ID")?,
            path: path(arg("").ok()),
        },
        Some("status") => Cmd::Status {
            id: arg("ID")?,
            path: path(arg("").ok()),
        },
        Some("plan") => Cmd::Plan {
            path: path(arg("").ok()),
        },
        Some("next") => Cmd::Next {
            path: path(arg("").ok()),
        },
        Some("run") => {
            let (feature, path) = id_and_path(arg("").ok(), arg("").ok());
            Cmd::Run { feature, path }
        }
        // Not in the help: `plumb run` starts it.
        Some("run-worker") => Cmd::RunWorker {
            name: arg("RUN")?,
            path: path(arg("").ok()),
        },
        Some("runs") => Cmd::Runs {
            path: path(arg("").ok()),
        },
        Some("stop") => {
            let (feature, path) = id_and_path(arg("").ok(), arg("").ok());
            Cmd::Stop { feature, path }
        }
        Some("lift") => Cmd::Lift {
            feature: arg("FEATURE")?,
            path: path(arg("").ok()),
        },
        Some("check") => {
            let (id, path) = id_and_path(arg("").ok(), arg("").ok());
            Cmd::Check { id, path }
        }
        Some("answer") => Cmd::Answer {
            feature: arg("FEATURE")?,
            words: arg("WORDS, in quotes,")?,
            path: path(arg("").ok()),
        },
        Some("accept") => Cmd::Accept {
            feature: arg("FEATURE")?,
            path: path(arg("").ok()),
            yes,
        },
        Some("send-back") => Cmd::SendBack {
            feature: arg("FEATURE")?,
            words: arg("WORDS, in quotes,")?,
            path: path(arg("").ok()),
        },
        Some("diff") => Cmd::Diff {
            range: arg("A..B")?,
            path: path(arg("").ok()),
        },
        Some("brief") => Cmd::Brief {
            goal: arg("GOAL")?,
            path: path(arg("").ok()),
            prompt,
        },
        Some("fix") => Cmd::Fix {
            target: arg("FILE:LINE or ID")?,
            path: path(arg("").ok()),
        },
        Some("rehash") => Cmd::Rehash {
            rule: arg("RULE")?,
            path: path(arg("").ok()),
        },
        Some("next-id") => Cmd::NextId {
            prefix: arg("PREFIX")?,
            path: path(arg("").ok()),
        },
        Some("migrate") => Cmd::Migrate {
            path: path(arg("").ok()),
        },
        Some("still") => Cmd::Still {
            code: arg("CODE")?,
            file: arg("FILE")?,
            ids: arg("IDS (comma-separated, or -)")?,
            path: path(arg("").ok()),
        },
        Some("agent-rules") => Cmd::AgentRules {
            path: path(arg("").ok()),
            write,
        },
        Some(other) => return Err(format!("unknown command '{other}'\n\n{USAGE}")),
    };
    if arg("").is_ok() {
        return Err(format!("too many arguments\n\n{USAGE}"));
    }
    Ok(cmd)
}

/// Both can be left out, so a first argument that is written like an ID is one.
fn id_and_path(a: Option<String>, b: Option<String>) -> (Option<String>, PathBuf) {
    let is_id = a
        .as_deref()
        .is_some_and(|a| plumb_core::ids::is_upper_kebab(a) || plumb_core::ids::is_what_id(a));
    let (id, path) = match (a, b) {
        (a, None) if !is_id => (None, a),
        (a, b) => (a, b),
    };
    (id, PathBuf::from(path.unwrap_or_else(|| ".".into())))
}

fn open(path: &Path) -> Result<Workspace, String> {
    Workspace::open(path).map_err(|e| e.to_string())
}

fn exit_for(graph: &Graph) -> ExitCode {
    if graph.error_count() > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn run(cmd: Cmd) -> Result<ExitCode, String> {
    let mut out = std::io::stdout().lock();
    // A closed pipe (`plumb plan | head`) ends quietly: the reader has what it wanted.
    let w = |r: std::io::Result<()>| {
        r.map_err(|e| match e.kind() {
            std::io::ErrorKind::BrokenPipe => String::new(),
            _ => e.to_string(),
        })
    };
    match cmd {
        Cmd::Help => {
            w(writeln!(out, "{USAGE}"))?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Version => {
            w(writeln!(out, "plumb {}", env!("CARGO_PKG_VERSION")))?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Lint { path, json } => {
            let ws = open(&path)?;
            let g = ws.graph();
            if json {
                let doc = serde_json::json!({ "root": g.root, "issues": g.issues });
                w(writeln!(out, "{}", to_json(&doc)?))?;
            } else {
                w(print_lint(&mut out, g))?;
            }
            Ok(exit_for(g))
        }
        Cmd::Graph { path } => {
            let ws = open(&path)?;
            w(writeln!(out, "{}", to_json(ws.graph())?))?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Show { id, path } => {
            let ws = open(&path)?;
            let g = &factory::with_runs(ws.graph(), &path)?;
            let node = g.node(&id).ok_or(format!("no node {id}"))?;
            w(print_show(&mut out, g, node))?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Status { id, path } => {
            let ws = open(&path)?;
            let node = ws.graph().node(&id).ok_or(format!("no node {id}"))?;
            let NodeData::Spec(what) = &node.data else {
                return Err(format!("{id} is not a spec; only specs have a status"));
            };
            w(writeln!(out, "{}", status_line(&id, what)))?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Plan { path } => {
            let ws = open(&path)?;
            w(print_plan(&mut out, ws.graph()))?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Next { path } => {
            let ws = open(&path)?;
            let n = plumb_core::stage::next(&factory::with_runs(ws.graph(), &path)?);
            w(write!(out, "{}", plumb_core::stage::to_text(&n)))?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Run { feature, path } => {
            let done = factory::run(&mut out, feature.as_deref(), &path)?;
            Ok(ExitCode::from(u8::from(!done)))
        }
        Cmd::RunWorker { name, path } => {
            plumb_run::work(&plumb_run::Store::open(&path)?, &name)?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Runs { path } => {
            factory::runs(&mut out, &path)?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Stop { feature, path } => {
            factory::stop(&mut out, feature.as_deref(), &path)?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Lift { feature, path } => {
            factory::lift(&mut out, &feature, &path)?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Check { id, path } => {
            let ok = factory::check(&mut out, id.as_deref(), &path)?;
            Ok(ExitCode::from(u8::from(!ok)))
        }
        Cmd::Answer {
            feature,
            words,
            path,
        } => {
            let done = factory::answer(&mut out, &feature, &words, &path)?;
            Ok(ExitCode::from(u8::from(!done)))
        }
        Cmd::Accept { feature, path, yes } => {
            let done = factory::accept(&mut out, &feature, &path, yes)?;
            Ok(ExitCode::from(u8::from(!done)))
        }
        Cmd::SendBack {
            feature,
            words,
            path,
        } => {
            let done = factory::send_back(&mut out, &feature, &words, &path)?;
            Ok(ExitCode::from(u8::from(!done)))
        }
        Cmd::Diff { range, path } => {
            let (a, b) = range
                .split_once("..")
                .filter(|(a, b)| !a.is_empty() && !b.is_empty() && !b.starts_with('.'))
                .ok_or("diff needs two versions, like v0.2.1..v0.2.2")?;
            let (old, new) = (git::workspace_at(&path, a)?, git::workspace_at(&path, b)?);
            let d = plumb_core::diff::diff(&old, &new);
            w(write!(out, "{}", plumb_core::diff::to_text(&d, a, b)))?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Brief { goal, path, prompt } => {
            let ws = open(&path)?;
            let make = if prompt {
                plumb_core::brief::prompt
            } else {
                plumb_core::brief::brief
            };
            let text = make(&ws, &goal).ok_or(format!("no goal {goal}"))?;
            w(write!(out, "{text}"))?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Fix { target, path } => {
            let ws = open(&path)?;
            let g = ws.graph();
            let found = find_issues(g, &target);
            if found.is_empty() {
                return Err(format!("no issue at {target}"));
            }
            for (n, issue) in found.iter().enumerate() {
                if n > 0 {
                    w(writeln!(out, "\n---\n"))?;
                }
                let prompt = fixes::prompt(issue, g).unwrap_or_default();
                w(writeln!(out, "{prompt}"))?;
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Rehash { rule, path } => {
            let ws = open(&path)?;
            let r = ws.rehash(&rule)?;
            let root = ws.root().ok_or("no repo root")?;
            std::fs::write(root.join(&*r.file), &r.text).map_err(|e| e.to_string())?;
            let old = r.old.as_deref().unwrap_or("none");
            w(writeln!(
                out,
                "{rule}: {old} → {} ({}:{})",
                r.new, r.file, r.line
            ))?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::NextId { prefix, path } => {
            let ws = open(&path)?;
            let id = ws.next_id(&prefix).ok_or(format!(
                "{prefix} isn't a valid prefix (capitals and digits, like CHECKOUT)"
            ))?;
            w(writeln!(out, "{id}"))?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::AgentRules { path, write } => agent_rules(&path, write),
        Cmd::Still {
            code,
            file,
            ids,
            path,
        } => still(&code, &file, &ids, &path),
        Cmd::Migrate { path } => {
            let ws = open(&path)?;
            let m = ws.migration();
            if !m.conflicts.is_empty() {
                let list: Vec<&str> = m.conflicts.iter().map(|p| &**p).collect();
                return Err(format!(
                    "nothing changed: these files already exist in the new layout: {}",
                    list.join(", ")
                ));
            }
            if m.is_empty() {
                w(writeln!(
                    out,
                    "Nothing to do: already in the current format."
                ))?;
                return Ok(ExitCode::SUCCESS);
            }
            apply_migration(&path, &m)?;
            w(writeln!(
                out,
                "Moved {} files and rewrote {}. Review with `git status`, then commit.",
                m.moves.len(),
                m.writes.len()
            ))?;
            if m.writes.iter().any(|(p, _)| p.ends_with("/vision.md")) {
                w(writeln!(
                    out,
                    "Every goal is under one starting mission. Write your vision and missions in {}/vision.md.",
                    ws.config().root
                ))?;
            }
            let toml = std::fs::read_to_string(path.join("intent.toml")).unwrap_or_default();
            if toml.contains("orphan-why") {
                w(writeln!(
                    out,
                    "intent.toml names orphan-why: rename it to orphan-goal (plumb only changes files in intent/)."
                ))?;
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// Moves first, then writes at the new paths, then removes folders the moves emptied.
fn apply_migration(root: &Path, m: &plumb_core::migrate::Migration) -> Result<(), String> {
    let io = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    for (from, to) in &m.moves {
        let (from, to) = (root.join(&**from), root.join(&**to));
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
        }
        std::fs::rename(&from, &to).map_err(|e| io(&from, e))?;
        if let Some(dir) = from.parent() {
            // Only succeeds once the folder is empty.
            let _ = std::fs::remove_dir(dir);
        }
    }
    for (p, text) in &m.writes {
        let p = root.join(&**p);
        std::fs::write(&p, text).map_err(|e| io(&p, e))?;
    }
    Ok(())
}

fn to_json<T: serde::Serialize>(v: &T) -> Result<String, String> {
    serde_json::to_string_pretty(v).map_err(|e| e.to_string())
}

fn print_lint(out: &mut impl Write, g: &Graph) -> std::io::Result<()> {
    let guide = fixes::guide();
    let shown: Vec<&Issue> = g.issues.iter().filter(|i| !i.ignored).collect();
    for i in &shown {
        let sev = match i.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        writeln!(
            out,
            "{}:{}:{}  {sev}  {}  {}",
            i.file,
            i.pos.line,
            i.pos.col,
            i.code.as_str(),
            i.message
        )?;
        if let Some(fix) = guide.get(i.code) {
            writeln!(out, "    fix: {}", fix.one_line)?;
        }
    }
    let errors = shown
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .count();
    let warnings = shown.len() - errors;
    let ignored = g.issues.len() - shown.len();
    let plural = |n: usize, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    let mut summary = format!(
        "{}: {}, {}",
        plural(shown.len(), "issue"),
        plural(errors, "error"),
        plural(warnings, "warning")
    );
    if ignored > 0 {
        summary.push_str(&format!(", {ignored} ignored"));
    }
    if !shown.is_empty() {
        writeln!(out)?;
    }
    writeln!(out, "{summary}")
}

fn status_line(id: &str, w: &plumb_core::model::SpecData) -> String {
    match &w.status_since {
        Some(since) => {
            let ev = if w.evidence.is_empty() {
                "no evidence".to_owned()
            } else {
                w.evidence.join(", ")
            };
            format!("{id} · {} since {since} · {ev}", w.status)
        }
        None if w.retired => format!("{id} · retired"),
        None => format!("{id} · {} (no ledger row)", w.status),
    }
}

fn print_show(out: &mut impl Write, g: &Graph, n: &Node) -> std::io::Result<()> {
    let kind = serde_json::to_value(n.kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    let head = match &n.data {
        NodeData::Spec(w) => status_line(&n.id, w),
        _ => n.id.to_string(),
    };
    writeln!(out, "{head}  ({kind})")?;
    let line = n.span.map_or(String::new(), |s| format!(":{}", s.line));
    writeln!(out, "{}{line}", n.file)?;
    let text = match &n.data {
        NodeData::Spec(w) => Some(w.text.as_str()),
        NodeData::Rule(r) => Some(r.text.as_str()),
        NodeData::Mission(m) => Some(m.text.as_str()),
        _ => n.title.as_deref(),
    };
    if let Some(t) = text {
        writeln!(out, "{t}")?;
    }
    if let NodeData::Spec(w) = &n.data
        && let Some(d) = &w.done_when
    {
        writeln!(out, "Done when: {d}")?;
    }
    if let NodeData::Spec(w) = &n.data {
        for c in &w.checks {
            writeln!(out, "Checked by: {c}")?;
        }
    }
    if let Some(s) = &n.summary {
        writeln!(out, "{s}")?;
    }
    if let NodeData::Feature(f) = &n.data {
        writeln!(out, "Stage: {}", f.stage.as_str())?;
        for x in &f.waits_for {
            writeln!(out, "  waits for {}: {}", x.id, x.why)?;
        }
    }
    if let NodeData::Idea(i) = &n.data {
        match (&i.became, &i.dropped) {
            (Some(f), _) => writeln!(out, "Said {} · became {f}", i.date)?,
            (_, Some(why)) => writeln!(out, "Said {} · dropped: {why}", i.date)?,
            _ => writeln!(out, "Said {} · waiting", i.date)?,
        }
        if let Some(stage) = i.stage {
            writeln!(out, "Stage: {}", stage.as_str())?;
        }
        writeln!(out, "{}", i.said)?;
    }
    let edge_line = |e: &plumb_core::Edge, other: &str| {
        let at = match (&e.file, e.at) {
            (Some(f), Some(p)) => format!("{f}:{}", p.line),
            _ => String::new(),
        };
        let kind = serde_json::to_value(e.kind)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        format!("  {kind:<9} {other:<20} {at}")
    };
    let outgoing: Vec<_> = g.edges.iter().filter(|e| e.from == n.id).collect();
    let incoming: Vec<_> = g.edges.iter().filter(|e| e.to == n.id).collect();
    if !outgoing.is_empty() {
        writeln!(out, "\nLinks out")?;
        for e in outgoing {
            writeln!(out, "{}", edge_line(e, &e.to))?;
        }
    }
    if !incoming.is_empty() {
        writeln!(out, "\nLinks in")?;
        for e in incoming {
            writeln!(out, "{}", edge_line(e, &e.from))?;
        }
    }
    let issues: Vec<_> = g
        .issues
        .iter()
        .filter(|i| !i.ignored && i.ids.contains(&n.id))
        .collect();
    if !issues.is_empty() {
        writeln!(out, "\nIssues")?;
        for i in issues {
            writeln!(
                out,
                "  {}:{}  {}  {}",
                i.file,
                i.pos.line,
                i.code.as_str(),
                i.message
            )?;
        }
    }
    Ok(())
}

/// Whats grouped by milestone (natural order, "no milestone" last), each group with counts
/// by status in status-list order.
fn print_plan(out: &mut impl Write, g: &Graph) -> std::io::Result<()> {
    use plumb_core::lint::milestone_cmp;
    use std::collections::BTreeMap;

    let mut groups: BTreeMap<String, Vec<(&str, &plumb_core::model::SpecData)>> = BTreeMap::new();
    for n in &g.nodes {
        if let NodeData::Spec(w) = &n.data
            && !w.retired
        {
            let m = w.milestone.clone().unwrap_or_default();
            groups.entry(m).or_default().push((&n.id, w));
        }
    }
    let mut names: Vec<&String> = groups.keys().collect();
    names.sort_by(|a, b| match (a.is_empty(), b.is_empty()) {
        (true, false) => std::cmp::Ordering::Greater,
        (false, true) => std::cmp::Ordering::Less,
        _ => milestone_cmp(a, b),
    });
    for (i, name) in names.into_iter().enumerate() {
        let whats = &groups[name];
        let mut counts: Vec<(String, usize)> = Vec::new();
        for (_, w) in whats {
            match counts.iter_mut().find(|(s, _)| **s == *w.status) {
                Some((_, c)) => *c += 1,
                None => counts.push((w.status.to_string(), 1)),
            }
        }
        let rank = |s: &str| {
            ["live", "built", "agreed", "idea"]
                .iter()
                .position(|x| *x == s)
                .unwrap_or(9)
        };
        counts.sort_by_key(|(s, _)| rank(s));
        let summary: Vec<String> = counts.iter().map(|(s, c)| format!("{c} {s}")).collect();
        let title = if name.is_empty() {
            "(no milestone)"
        } else {
            name.as_str()
        };
        if i > 0 {
            writeln!(out)?;
        }
        writeln!(
            out,
            "{title}  {} specs · {}",
            whats.len(),
            summary.join(" · ")
        )?;
        for (id, w) in whats {
            let text: String = w.text.chars().take(72).collect();
            let more = if w.text.chars().count() > 72 {
                "…"
            } else {
                ""
            };
            writeln!(out, "  {id:<10} {:<7} {text}{more}", w.status)?;
        }
    }
    let ideas: Vec<(&Node, &plumb_core::model::IdeaData)> = g
        .nodes
        .iter()
        .filter_map(|n| match &n.data {
            NodeData::Idea(i) if i.stage.is_some() => Some((n, i)),
            _ => None,
        })
        .collect();
    if !ideas.is_empty() {
        writeln!(out, "\nIdeas waiting")?;
        for (n, i) in ideas {
            let first = i.said.lines().next().unwrap_or("");
            let text: String = first
                .trim_start_matches('#')
                .trim()
                .chars()
                .take(72)
                .collect();
            writeln!(out, "  {}  {}  {text}", n.id, i.date)?;
        }
    }
    let unchecked = groups
        .values()
        .flatten()
        .filter(|(_, w)| matches!(&*w.status, "built" | "live") && w.checks.is_empty())
        .count();
    match unchecked {
        0 => Ok(()),
        1 => writeln!(out, "\n1 built spec names no check"),
        n => writeln!(out, "\n{n} built specs name no check"),
    }
}

/// Issues at `file:line[:col]`, or about an ID.
fn find_issues<'a>(g: &'a Graph, target: &str) -> Vec<&'a Issue> {
    let live = g.issues.iter().filter(|i| !i.ignored);
    let mut parts = target.split(':');
    let file = parts.next().unwrap_or("");
    let line: Option<u32> = parts.next().and_then(|l| l.parse().ok());
    let col: Option<u32> = parts.next().and_then(|c| c.parse().ok());
    match line {
        Some(line) => live
            .filter(|i| {
                (*i.file == *file || i.file.ends_with(&format!("/{file}")))
                    && i.pos.line == line
                    && col.is_none_or(|c| i.pos.col == c)
            })
            .collect(),
        None => live
            .filter(|i| i.ids.iter().any(|id| **id == *target))
            .collect(),
    }
}

/// AGENT-1, AGENT-2: print the rules, or keep them in `<intent>/CLAUDE.md`. Writes only that
/// file, and never one that it didn't write itself.
fn agent_rules(path: &Path, write: bool) -> Result<ExitCode, String> {
    let ws = open(path)?;
    let root = ws.config().root.clone();
    let text = fixes::agent_rules(&root);
    if !write {
        print!("{text}");
        return Ok(ExitCode::SUCCESS);
    }
    let rel = format!("{root}/CLAUDE.md");
    let file = path.join(&rel);
    match std::fs::read_to_string(&file) {
        Ok(old) if old == text => {
            println!("{rel} is up to date.");
            return Ok(ExitCode::SUCCESS);
        }
        Ok(old) if !old.starts_with(fixes::AGENT_RULES_MARK) => {
            return Err(format!(
                "{rel} was not written by plumb, so it is left alone. Move it aside, or copy the output of `plumb agent-rules` into it."
            ));
        }
        _ => {}
    }
    if !path.join(&root).is_dir() {
        return Err(format!("{} has no {root}/ folder.", path.display()));
    }
    std::fs::write(&file, &text).map_err(|e| format!("{rel}: {e}"))?;
    println!("Wrote {rel}. Claude Code reads it whenever it works in {root}/.");
    Ok(ExitCode::SUCCESS)
}

/// AGENT-3, run as a Claude Code Stop hook. While the issue is still reported, it prints a
/// `block` decision so Claude keeps going, once: when the hook input says Claude is already
/// continuing because of this hook, it lets Claude stop, so a fix Claude can't make never
/// loops. It always exits 0, so a broken hook never blocks.
fn still(code: &str, file: &str, ids: &str, path: &Path) -> Result<ExitCode, String> {
    use std::io::{IsTerminal, Read};
    let code = plumb_core::Code::parse(code).ok_or(format!("unknown code '{code}'"))?;
    let ids: Vec<&str> = if ids == "-" {
        vec![]
    } else {
        ids.split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect()
    };
    let mut input = String::new();
    if !std::io::stdin().is_terminal() {
        let _ = std::io::stdin().read_to_string(&mut input);
    }
    let again = serde_json::from_str::<serde_json::Value>(&input)
        .ok()
        .and_then(|v| v.get("stop_hook_active")?.as_bool())
        .unwrap_or(false);
    let ws = open(path)?;
    let Some(issue) = fixes::still_reported(ws.graph(), code, file, &ids) else {
        return Ok(ExitCode::SUCCESS);
    };
    if again {
        return Ok(ExitCode::SUCCESS);
    }
    let reason = format!(
        "plumb lint still reports the issue you were asked to fix: {}:{}: {} {} Keep going until `plumb lint` no longer reports it, or, if it can't be fixed within intent/, say why and what the person should decide.",
        issue.file,
        issue.pos.line,
        issue.code.as_str(),
        issue.message
    );
    let out = serde_json::json!({ "decision": "block", "reason": reason });
    println!("{out}");
    Ok(ExitCode::SUCCESS)
}
