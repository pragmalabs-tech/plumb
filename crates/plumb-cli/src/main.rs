//! `plumb`: check intent from the command line or CI (intent/what/cli.md).
//!
//! Exit codes (format-spec §11.14): 0 no unignored errors, 1 errors, 2 usage or I/O failure.

use std::path::PathBuf;
use std::process::ExitCode;

use plumb_core::Workspace;

const USAGE: &str = "\
plumb: check a repo's intent files

Usage:
  plumb lint   [PATH] [--json]   list every issue
  plumb graph  [PATH] --json     print the whole model
  plumb show   <ID> [PATH]       a node, its fields and its links
  plumb status <ID> [PATH]       status, since when, and evidence

PATH is the repo root (default: current folder).";

enum Cmd {
    Lint { path: PathBuf, json: bool },
    Graph { path: PathBuf },
    Show { id: String, path: PathBuf },
    Status { id: String, path: PathBuf },
    Help,
    Version,
}

fn main() -> ExitCode {
    match parse_args().and_then(run) {
        Ok(code) => code,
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

    while let Some(arg) = parser.next().map_err(|e| e.to_string())? {
        match arg {
            Long("json") => json = true,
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
    let cmd = match sub.as_deref() {
        None => Cmd::Help,
        Some("lint") => Cmd::Lint {
            path: path(pos.next()),
            json,
        },
        Some("graph") if json => Cmd::Graph {
            path: path(pos.next()),
        },
        Some("graph") => return Err("graph needs --json".into()),
        Some(c @ ("show" | "status")) => {
            let id = pos.next().ok_or(format!("{c} needs an ID\n\n{USAGE}"))?;
            let path = path(pos.next());
            if c == "show" {
                Cmd::Show { id, path }
            } else {
                Cmd::Status { id, path }
            }
        }
        Some(other) => return Err(format!("unknown command '{other}'\n\n{USAGE}")),
    };
    if pos.next().is_some() {
        return Err(format!("too many arguments\n\n{USAGE}"));
    }
    Ok(cmd)
}

fn run(cmd: Cmd) -> Result<ExitCode, String> {
    match cmd {
        Cmd::Help => {
            println!("{USAGE}");
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Version => {
            println!("plumb {}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Graph { path } => {
            let ws = Workspace::open(&path).map_err(|e| e.to_string())?;
            let json = serde_json::to_string_pretty(ws.graph()).map_err(|e| e.to_string())?;
            println!("{json}");
            Ok(ExitCode::SUCCESS)
        }
        // Scaffold: these fail loudly until the parser lands, so CI can't pass by accident.
        Cmd::Lint { path, json } => {
            let ws = Workspace::open(&path).map_err(|e| e.to_string())?;
            let mode = if json { "lint --json" } else { "lint" };
            Err(format!(
                "{mode} is not built yet (M1 step 9); {} intent files found",
                ws.files().len()
            ))
        }
        Cmd::Show { id, path } | Cmd::Status { id, path } => {
            let ws = Workspace::open(&path).map_err(|e| e.to_string())?;
            match ws.graph().node(&id) {
                Some(_) => Err("show/status output is not built yet (M1 step 10)".into()),
                None => Err(format!("no node {id} (the parser lands in M1 steps 3–8)")),
            }
        }
    }
}
