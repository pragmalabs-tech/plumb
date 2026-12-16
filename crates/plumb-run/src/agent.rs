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
    pub seconds: u64,
    pub says: String,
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
        _ => &["Read", "Glob", "Grep"],
    };
    Agent {
        job: job.to_owned(),
        model: file.model,
        tools: file
            .tools
            .unwrap_or_else(|| usual.iter().map(|t| (*t).to_owned()).collect()),
        writes: file.writes,
        seconds: file.seconds.unwrap_or(2 * 3600),
        says: file.says,
    }
}
