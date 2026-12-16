//! The repo's own skills and MCP servers, and which of them one agent is given (AGENTS-3,
//! AGENTS-4).

use std::collections::BTreeSet;
use std::path::Path;

use plumb_core::md::frontmatter;
use serde_json::{Map, Value, json};

use crate::agent::Agent;
use crate::git;

const SKILLS: &str = ".claude/skills";
const SERVERS: &str = ".mcp.json";

/// A skill in `.claude/skills/`. Claude Code knows it by its folder's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    /// What it does, in its own words.
    pub about: String,
}

/// A server in `.mcp.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub name: String,
    /// The command it's started with, or its address.
    pub about: String,
}

pub fn skills(repo: &Path, rev: &str) -> Result<Vec<Skill>, String> {
    let list = git::text(
        repo,
        &[
            "ls-tree",
            "-z",
            "--name-only",
            rev,
            "--",
            &format!("{SKILLS}/"),
        ],
    )?;
    Ok(list
        .split('\0')
        .filter_map(|path| {
            let text = git::text(repo, &["show", &format!("{rev}:{path}/SKILL.md")]).ok()?;
            let about = frontmatter::split(&text)
                .0
                .and_then(|f| f.scalar("description").map(|(d, _)| d.trim().to_owned()));
            Some(Skill {
                name: path.rsplit('/').next()?.to_owned(),
                about: about.unwrap_or_default(),
            })
        })
        .collect())
}

pub fn servers(repo: &Path, rev: &str) -> Result<Vec<Server>, String> {
    let all = configs(repo, rev)?;
    Ok(all
        .iter()
        .map(|(name, c)| {
            let word = |k: &str| c[k].as_str().map(str::to_owned);
            let args = c["args"].as_array().into_iter().flatten();
            let args = args.filter_map(Value::as_str).map(|a| format!(" {a}"));
            Server {
                name: name.clone(),
                about: word("command")
                    .map(|cmd| cmd + &args.collect::<String>())
                    .or_else(|| word("url"))
                    .unwrap_or_default(),
            }
        })
        .collect())
}

fn configs(repo: &Path, rev: &str) -> Result<Map<String, Value>, String> {
    let listed = git::text(repo, &["ls-tree", "--name-only", rev, "--", SERVERS])?;
    if listed.is_empty() {
        return Ok(Map::new());
    }
    let text = git::text(repo, &["show", &format!("{rev}:{SERVERS}")])?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{SERVERS}: {e}"))?;
    Ok(v["mcpServers"].as_object().cloned().unwrap_or_default())
}

/// What one call of `claude` is given, beside its tools.
#[derive(Debug, Default)]
pub struct Kit {
    pub on: Vec<String>,
    /// Every other skill in the folders it works in: each is switched off by name.
    pub off: Vec<String>,
    pub servers: Map<String, Value>,
}

impl Kit {
    /// What the agent has, as `rev` says in `copy`, when it works in `cwd`. A skill or a server
    /// that its own branch adds isn't in it.
    pub fn new(agent: &Agent, copy: &Path, rev: &str, cwd: &Path) -> Result<Kit, String> {
        let (on, off): (Vec<_>, Vec<_>) = skills(copy, rev)?
            .into_iter()
            .map(|s| s.name)
            .partition(|s| agent.has_skill(s));
        let mut off: BTreeSet<String> = off.into_iter().collect();
        for dir in [cwd.join(SKILLS), cwd.join("repo").join(SKILLS)] {
            let found = std::fs::read_dir(dir).into_iter().flatten().flatten();
            off.extend(
                found
                    .map(|d| d.file_name().to_string_lossy().into_owned())
                    .filter(|s| !on.contains(s)),
            );
        }
        let mut servers = Map::new();
        // Read only when it has one: a mistake in the file mustn't stop an agent without any.
        if !agent.servers.is_empty() {
            servers = configs(copy, rev)?;
            servers.retain(|name, _| agent.servers.contains(name));
        }
        if cwd != copy {
            servers.values_mut().for_each(in_repo);
        }
        Ok(Kit {
            on,
            off: off.into_iter().collect(),
            servers,
        })
    }

    /// `mcp__NAME`, as Claude Code starts the names of a server's tools.
    pub fn server_tools(&self) -> Vec<String> {
        let plain = |c: char| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        };
        self.servers
            .keys()
            .map(|n| format!("mcp__{}", n.chars().map(plain).collect::<String>()))
            .collect()
    }
}

/// The Validator works beside the repo, not in it, and a server's command is written to be
/// started at the top of the repo.
fn in_repo(config: &mut Value) {
    let Some(command) = config["command"].as_str().map(str::to_owned) else {
        return;
    };
    let mut args = vec![
        json!("-c"),
        json!("cd repo && exec \"$0\" \"$@\""),
        json!(command),
    ];
    args.extend(config["args"].as_array().cloned().unwrap_or_default());
    config["command"] = json!("sh");
    config["args"] = json!(args);
}

/// Puts the agent's skills where Claude Code looks for them, for one that doesn't work in the
/// repo itself. They are the ones on `rev`, so a branch can't change what its Validator is told.
pub fn lay_out(agent: &Agent, copy: &Path, rev: &str, desk: &Path) -> Result<(), String> {
    let mut paths: Vec<String> = skills(copy, rev)?
        .into_iter()
        .filter(|s| agent.has_skill(&s.name))
        .map(|s| format!("{SKILLS}/{}", s.name))
        .collect();
    if paths.is_empty() {
        return Ok(());
    }
    paths.insert(0, rev.to_owned());
    git::unpack(
        copy,
        &paths.iter().map(String::as_str).collect::<Vec<_>>(),
        desk,
    )
}
