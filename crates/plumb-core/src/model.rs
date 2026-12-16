//! The model `plumb graph --json` prints and the app keeps in memory
//! (format-spec §6). Fields are only ever added, never renamed.
//!
//! Field order in these structs is the JSON key order; keep it stable.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Serialize;

use crate::text::{Pos, Span};

/// An ID, a design name, a journey name or a repo-relative doc path. Cheap to clone.
pub type Id = Arc<str>;

/// A repo-relative path with `/` separators, such as `intent/features/checkout.md`.
pub type RelPath = Arc<str>;

pub const MODEL_VERSION: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    Goal,
    Feature,
    Spec,
    Rule,
    Design,
    Component,
    Journey,
    Doc,
    /// A decision record in `decisions/` (DECIDE-1).
    Decision,
    /// The product's vision, `vision.md` (VISION-1). Its ID is the file's path.
    Vision,
    /// An idea in `ideas/`, in the words it was said (INBOX-1).
    Idea,
    /// An agent's job, model, tools and limits, in `agents/` (RUN-7).
    Agent,
    /// One mission in the vision. Goals name the one they serve (VISION-2).
    Mission,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Node {
    pub kind: NodeKind,
    pub id: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    pub file: RelPath,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<Span>,
    #[serde(flatten)]
    pub data: NodeData,
}

/// The fields that depend on the node's kind.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum NodeData {
    Goal(GoalData),
    Feature(FeatureData),
    Spec(SpecData),
    Rule(RuleData),
    Design(DesignData),
    Component(ComponentData),
    Decision(DecisionData),
    Vision(VisionData),
    Idea(IdeaData),
    Agent(AgentData),
    Mission(MissionData),
    /// Journeys and docs carry nothing beyond the common fields.
    None(Empty),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Empty {}

/// A decision: the question, the options weighed, and the choice. No choice means it is
/// still open (format-spec §2, DECIDE-1).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DecisionData {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    pub options: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choice: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decided_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
}

impl DecisionData {
    pub fn is_open(&self) -> bool {
        self.choice.is_none()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct IdeaData {
    /// Everything under the frontmatter, exactly as written.
    pub said: String,
    pub date: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal: Option<Id>,
    /// `idea` while it waits; none once it became a feature or was dropped (INBOX-2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<Stage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub became: Option<Id>,
    /// Why it was dropped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dropped: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, String>,
}

/// What an agent does and what it may use (RUN-7). Anything left out has Plumb's default.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AgentData {
    /// One of [`AgentData::JOBS`].
    pub job: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// None when the file doesn't say; an empty list turns every tool off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<String>>,
    /// Folders outside its copy of the repo that its commands may write to.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub writes: Vec<String>,
    /// The repo's skills it has, by folder name (AGENTS-3). None when the file doesn't say:
    /// then it has all of them if `Skill` is in its tools, and none otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skills: Option<Vec<String>>,
    /// The servers in `.mcp.json` that it can use (AGENTS-4).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub servers: Vec<String>,
    /// The time limit for one feature.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
    /// Everything under the title: what it's told, beside its job.
    pub says: String,
}

impl AgentData {
    pub const JOBS: [&str; 4] = ["builder", "validator", "master", "shaper"];
    /// Claude Code's own tools that an agent can have.
    pub const TOOLS: [&str; 13] = [
        "Read",
        "Edit",
        "Write",
        "NotebookEdit",
        "Bash",
        "Glob",
        "Grep",
        "LSP",
        "Skill",
        "Agent",
        "TodoWrite",
        "WebFetch",
        "WebSearch",
    ];

    /// `90s`, `45m` or `2h`, in seconds.
    pub fn seconds(s: &str) -> Option<u64> {
        let unit = match s.chars().last()? {
            's' => 1,
            'm' => 60,
            'h' => 3600,
            _ => return None,
        };
        let n: u64 = s.get(..s.len() - 1)?.trim().parse().ok()?;
        n.checked_mul(unit).filter(|n| *n > 0)
    }
}

/// The vision itself is the node's `summary`: the first paragraph after the title.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct VisionData {
    /// In the written order, the most important first.
    pub missions: Vec<Id>,
    pub not_doing: Vec<String>,
    /// Made by `plumb migrate` and not yet written by a person (VISION-4).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unwritten: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct MissionData {
    pub text: String,
    /// 1 is the most important.
    pub order: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct GoalData {
    /// The mission this goal serves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mission: Option<Id>,
    /// `metric`, `target`, `now`, `owner` and any unknown frontmatter keys.
    pub fields: BTreeMap<String, String>,
}

/// Where a feature is, worked out from its files and never typed (STAGES-2). Executing,
/// Checking and Accept come from its run instead, so `Graph` never has them by itself: see
/// `stage::with_runs`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// No specs yet.
    #[default]
    Idea,
    /// Some spec isn't agreed.
    Discussion,
    /// Every spec is agreed, and something is in the way: see `waits_for`.
    Decided,
    /// Every spec is agreed and nothing is in the way.
    Ready,
    /// The Builder is at work, or waits to go on.
    Executing,
    /// The checks run, or the Validator judges them.
    Checking,
    /// Proven, and the owner is next.
    Accept,
    /// Every spec is built.
    Done,
}

impl Stage {
    pub fn as_str(self) -> &'static str {
        match self {
            Stage::Idea => "Idea",
            Stage::Discussion => "Discussion",
            Stage::Decided => "Decided",
            Stage::Ready => "Ready",
            Stage::Executing => "Executing",
            Stage::Checking => "Checking",
            Stage::Accept => "Accept",
            Stage::Done => "Done",
        }
    }
}

/// One thing a feature waits for: a feature or spec it needs, its own spec with an error, or the
/// Master's hold (`stage::MASTER`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Wait {
    pub id: Id,
    pub why: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct FeatureData {
    pub goals: Vec<Id>,
    pub stage: Stage,
    /// Features that must be done first (STAGES-1).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<Id>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub waits_for: Vec<Wait>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub journey: Option<Id>,
    /// The milestone or release its whats ship in, unless a what says otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub milestone: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, String>,
}

/// How a spec is proven: one `Checked by:` line (CHECKED-1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub kind: CheckKind,
    /// The test's name, the command line, the screenshot's name, or who checks.
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckKind {
    Test,
    Command,
    Shot,
    Hand,
}

impl Check {
    /// `test NAME`, `command LINE`, `shot NAME` or `hand: WHO`. Backticks around the value
    /// are dropped.
    pub fn parse(s: &str) -> Option<Check> {
        let s = s.trim();
        let (kind, rest) = [
            ("test ", CheckKind::Test),
            ("command ", CheckKind::Command),
            ("shot ", CheckKind::Shot),
            ("hand:", CheckKind::Hand),
        ]
        .into_iter()
        .find_map(|(p, k)| Some((k, s.strip_prefix(p)?)))?;
        let value = rest.trim().trim_matches('`').trim();
        let one_word = !value.contains(char::is_whitespace);
        let ok =
            !value.is_empty() && (one_word || matches!(kind, CheckKind::Command | CheckKind::Hand));
        ok.then(|| Check {
            kind,
            value: value.to_owned(),
        })
    }
}

impl std::fmt::Display for Check {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = match self.kind {
            CheckKind::Test => "test",
            CheckKind::Command => "command",
            CheckKind::Shot => "shot",
            CheckKind::Hand => "hand:",
        };
        write!(f, "{kind} {}", self.value)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SpecData {
    pub feature: Id,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done_when: Option<String>,
    /// One for each `Checked by:` line.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<Check>,
    pub retired: bool,
    /// From the ledger only. A what with no row is the first status (`idea`).
    pub status: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_since: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<String>,
    /// The milestone it ships in: its own `Milestone:` field, else its feature's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub milestone: Option<String>,
    /// Unknown field keys, kept and shown, not linted.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RuleData {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_hash: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DesignData {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short_id: Option<String>,
    pub states: Vec<DesignState>,
    pub components: Vec<Id>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DesignState {
    pub name: String,
    pub specs: Vec<Id>,
    pub rules: Vec<Id>,
    pub line: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ComponentData {
    pub variants: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EdgeKind {
    /// feature → goal, and goal → mission
    Serves,
    /// feature → what
    Contains,
    Clashes,
    Needs,
    Follows,
    /// what → design
    Design,
    /// design state → what
    Shows,
    /// design state → rule
    Applies,
    /// design → component
    Uses,
    /// any hashtag
    Mentions,
    /// Markdown link to a file
    Links,
    /// rule → doc
    Source,
    /// spec → the decision that shaped it (`Decided by:`)
    Decided,
    /// idea → the feature it became
    Became,
}

/// One link, stored once with the position where it was written.
/// `Graph` gives every node both its outgoing and incoming edges.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Edge {
    pub from: Id,
    pub to: Id,
    pub kind: EdgeKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<RelPath>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub at: Option<Pos>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

/// Lint codes (format-spec §7). The names are stable: tools and ignore comments use them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Code {
    Parse,
    DuplicateId,
    BrokenLink,
    Clash,
    MissingDoneWhen,
    NeedsDesign,
    SaysHow,
    OrphanDesign,
    OrphanGoal,
    SourceChanged,
    NoEvidence,
    UnknownStatus,
    RetiredLinked,
    NeedsLater,
    UnfollowedRule,
    OldLayout,
    OpenDecision,
    NoVision,
    UnwrittenVision,
    NoMission,
    OrphanMission,
    BadCheck,
    NoCheck,
    NeedsCircle,
    BadAgent,
}

impl Code {
    pub const ALL: [Code; 25] = [
        Code::Parse,
        Code::DuplicateId,
        Code::BrokenLink,
        Code::Clash,
        Code::MissingDoneWhen,
        Code::NeedsDesign,
        Code::SaysHow,
        Code::OrphanDesign,
        Code::OrphanGoal,
        Code::SourceChanged,
        Code::NoEvidence,
        Code::UnknownStatus,
        Code::RetiredLinked,
        Code::NeedsLater,
        Code::UnfollowedRule,
        Code::OldLayout,
        Code::OpenDecision,
        Code::NoVision,
        Code::UnwrittenVision,
        Code::NoMission,
        Code::OrphanMission,
        Code::BadCheck,
        Code::NoCheck,
        Code::NeedsCircle,
        Code::BadAgent,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Code::Parse => "parse",
            Code::DuplicateId => "duplicate-id",
            Code::BrokenLink => "broken-link",
            Code::Clash => "clash",
            Code::MissingDoneWhen => "missing-done-when",
            Code::NeedsDesign => "needs-design",
            Code::SaysHow => "says-how",
            Code::OrphanDesign => "orphan-design",
            Code::OrphanGoal => "orphan-goal",
            Code::SourceChanged => "source-changed",
            Code::NoEvidence => "no-evidence",
            Code::UnknownStatus => "unknown-status",
            Code::RetiredLinked => "retired-linked",
            Code::NeedsLater => "needs-later",
            Code::UnfollowedRule => "unfollowed-rule",
            Code::OldLayout => "old-layout",
            Code::OpenDecision => "open-decision",
            Code::NoVision => "no-vision",
            Code::UnwrittenVision => "unwritten-vision",
            Code::NoMission => "no-mission",
            Code::OrphanMission => "orphan-mission",
            Code::BadCheck => "bad-check",
            Code::NoCheck => "no-check",
            Code::NeedsCircle => "needs-circle",
            Code::BadAgent => "bad-agent",
        }
    }

    pub fn parse(s: &str) -> Option<Code> {
        Code::ALL.into_iter().find(|c| c.as_str() == s)
    }

    /// Codes that are off unless `intent.toml` `[lint]` turns them on (format-spec §11.20).
    pub fn on_by_default(self) -> bool {
        !matches!(self, Code::UnfollowedRule)
    }

    pub fn severity(self) -> Severity {
        match self {
            Code::Parse
            | Code::DuplicateId
            | Code::BrokenLink
            | Code::Clash
            | Code::UnknownStatus
            | Code::OldLayout
            | Code::NoVision
            | Code::NoMission
            | Code::BadCheck
            | Code::NoCheck
            | Code::NeedsCircle
            | Code::BadAgent => Severity::Error,
            _ => Severity::Warning,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Issue {
    pub code: Code,
    pub severity: Severity,
    pub file: RelPath,
    #[serde(flatten)]
    pub pos: Pos,
    /// One sentence that says what to do.
    pub message: String,
    pub ids: Vec<Id>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ignored: bool,
}

impl Issue {
    /// Output order (format-spec §11.13): file, line, col, code.
    pub fn sort_key(&self) -> (&str, Pos, Code) {
        (&self.file, self.pos, self.code)
    }
}

/// The whole model. Derived: rebuilt from the per-file models after every change.
#[derive(Debug, Clone, Serialize)]
pub struct Graph {
    pub version: u32,
    pub root: String,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub issues: Vec<Issue>,
}

impl Graph {
    pub fn empty(root: impl Into<String>) -> Self {
        Graph {
            version: MODEL_VERSION,
            root: root.into(),
            nodes: Vec::new(),
            edges: Vec::new(),
            issues: Vec::new(),
        }
    }

    pub fn error_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|i| !i.ignored && i.severity == Severity::Error)
            .count()
    }

    pub fn node(&self, id: &str) -> Option<&Node> {
        // A by-id index arrives with `link` (architecture §4.2); linear is fine until then.
        self.nodes.iter().find(|n| &*n.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_names_round_trip() {
        for c in Code::ALL {
            assert_eq!(Code::parse(c.as_str()), Some(c));
            assert_eq!(
                serde_json::to_value(c).unwrap(),
                serde_json::Value::from(c.as_str())
            );
        }
    }

    #[test]
    fn severities_match_spec_table() {
        let errors: Vec<_> = Code::ALL
            .into_iter()
            .filter(|c| c.severity() == Severity::Error)
            .map(Code::as_str)
            .collect();
        assert_eq!(
            errors,
            [
                "parse",
                "duplicate-id",
                "broken-link",
                "clash",
                "unknown-status",
                "old-layout",
                "no-vision",
                "no-mission",
                "bad-check",
                "no-check",
                "needs-circle",
                "bad-agent"
            ]
        );
    }

    #[test]
    fn issue_json_matches_expected_issues_shape() {
        let issue = Issue {
            code: Code::Clash,
            severity: Severity::Error,
            file: "intent/features/checkout.md".into(),
            pos: Pos { line: 27, col: 14 },
            message: "m".into(),
            ids: vec!["CHECKOUT-5".into(), "REFERRAL-2".into()],
            ignored: false,
        };
        assert_eq!(
            serde_json::to_string(&issue).unwrap(),
            r#"{"code":"clash","severity":"error","file":"intent/features/checkout.md","line":27,"col":14,"message":"m","ids":["CHECKOUT-5","REFERRAL-2"]}"#
        );
    }

    #[test]
    fn node_json_is_flat() {
        let node = Node {
            kind: NodeKind::Rule,
            id: "RULE-VAT".into(),
            title: None,
            summary: None,
            file: "intent/_foundation/rules.md".into(),
            span: None,
            data: NodeData::Rule(RuleData {
                text: "Prices shown to customers include VAT.".into(),
                ..Default::default()
            }),
        };
        assert_eq!(
            serde_json::to_string(&node).unwrap(),
            r#"{"kind":"rule","id":"RULE-VAT","file":"intent/_foundation/rules.md","text":"Prices shown to customers include VAT."}"#
        );
    }
}
