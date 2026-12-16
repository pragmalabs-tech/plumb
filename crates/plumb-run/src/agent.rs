//! The agents: what the repo's files in `intent/agents/` say, over Plumb's defaults (RUN-7).

use plumb_core::Workspace;
use plumb_core::model::{AgentData, NodeData};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub job: String,
    /// None is Claude Code's own default.
    pub model: Option<String>,
    pub tools: Vec<String>,
    pub writes: Vec<String>,
    /// The repo's skills it has. None when its file doesn't say.
    pub skills: Option<Vec<String>>,
    /// The repo's MCP servers it can use.
    pub servers: Vec<String>,
    pub seconds: u64,
    pub says: String,
}

impl Agent {
    /// `skills` says which it has. Without it, the tool `Skill` means all of them (AGENTS-3).
    pub fn has_skill(&self, name: &str) -> bool {
        match &self.skills {
            Some(l) => l.iter().any(|s| s == name),
            None => self.tools.iter().any(|t| t == "Skill"),
        }
    }

    /// Where it works and what it makes, in one line.
    pub fn does(&self) -> &'static str {
        match self.job.as_str() {
            "builder" => "Builds a ready feature, in its own copy of the repo.",
            "validator" => "Says whether the checks really prove each spec.",
            "shaper" => "Talks an idea through with you, and writes its specs.",
            _ => "Looks at what is ready, and holds what would go wrong.",
        }
    }

    /// What it may change. Like `never`, this is how the runner works.
    pub fn may(&self) -> &'static str {
        match self.job.as_str() {
            "builder" => "Code, tests and docs, in its own copy of the repo and on its own branch.",
            "validator" => "Nothing. The copy it looks at is thrown away.",
            "shaper" => "The file of the feature you discuss. It's a draft until you agree it.",
            _ => "Only what waits: it can hold a feature, and says why.",
        }
    }

    /// When it stops and leaves it to the owner.
    pub fn asks(&self) -> &'static str {
        match self.job.as_str() {
            "builder" => "A spec leaves out a what or a why, or its checks fail twice.",
            "validator" => {
                "Never. What isn’t proven goes back to the Builder once, then comes to you."
            }
            "shaper" => "A what or a why is yours to choose. It asks one question at a time.",
            _ => "Never. You can lift what it holds.",
        }
    }

    /// What it must never do (AGENTS-1). This is how the runner works, not a setting: no file and
    /// no screen can change it.
    pub fn never(&self) -> &'static [&'static str] {
        match self.job.as_str() {
            // goalposts.rs, git::copy and the sandbox in claude.rs.
            "builder" => &[
                "Change a spec you agreed, its check or the ledger",
                "Change your checkout or main",
                "Push",
            ],
            // prompt::validator and git::export; its desk is thrown away.
            "validator" => &[
                "See why the Builder did what it did",
                "Change what it checks",
                "Accept for you",
            ],
            // shape.rs: only the feature's file is taken from its copy, and only Agree commits it.
            "shaper" => &[
                "Agree a spec for you",
                "Change another feature, the vision or the ledger",
                "Change anything outside intent/",
            ],
            // master.rs: its answer can only hold, and the copy is cleaned after it.
            _ => &[
                "Start what Plumb holds back",
                "Change any file",
                "Hold a feature again after you lift it",
            ],
        }
    }
}

/// The agent for a job.
pub fn agent(ws: &Workspace, job: &str) -> Agent {
    let file = ws.graph().nodes.iter().find_map(|n| match &n.data {
        NodeData::Agent(a) if a.job == job => Some(a.clone()),
        _ => None,
    });
    let file: AgentData = file.unwrap_or_default();
    let usual: &[&str] = match job {
        "builder" => &["Read", "Edit", "Write", "Bash", "Glob", "Grep"],
        "shaper" => &["Read", "Edit", "Write", "Glob", "Grep"],
        _ => &["Read", "Glob", "Grep"],
    };
    Agent {
        job: job.to_owned(),
        model: file.model,
        tools: file
            .tools
            .unwrap_or_else(|| usual.iter().map(|t| (*t).to_owned()).collect()),
        writes: file.writes,
        skills: file.skills,
        servers: file.servers,
        seconds: file.seconds.unwrap_or(2 * 3600),
        says: file.says,
    }
}
