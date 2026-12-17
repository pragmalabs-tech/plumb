//! Every agent as the owner sees and sets it up (AGENTS-1..4). What is shown is what the next
//! run would be given, so it's read from `main`, as the run does.

use plumb_core::model::{AgentData, NodeData};
use plumb_core::{Workspace, patch};

use crate::agent::{Agent, agent};
use crate::kit::{self, Server, Skill};
use crate::store::{Phase, Run, State, Store};
use crate::{git, owner, shape};

pub struct Crew {
    /// The commit of `main` it was read from.
    pub at: String,
    /// One for each job, whether or not it has a file.
    pub agents: Vec<Agent>,
    /// The file of each of them, where there is one.
    pub files: Vec<Option<String>>,
    pub skills: Vec<Skill>,
    /// Or why `.mcp.json` can't be read.
    pub servers: Result<Vec<Server>, String>,
}

/// The commit that the next run would start from.
pub fn at(store: &Store) -> Result<String, String> {
    git::sha(&store.repo, git::main_branch(&store.repo)?)
}

pub fn crew(store: &Store) -> Result<Crew, String> {
    let at = at(store)?;
    let ws = git::workspace_at(&store.repo, &at)?;
    Ok(Crew {
        agents: AgentData::JOBS.iter().map(|j| agent(&ws, j)).collect(),
        files: AgentData::JOBS.iter().map(|j| file(&ws, j)).collect(),
        skills: kit::skills(&store.repo, &at)?,
        servers: kit::servers(&store.repo, &at),
        at,
    })
}

fn file(ws: &Workspace, job: &str) -> Option<String> {
    ws.graph().nodes.iter().find_map(|n| match &n.data {
        NodeData::Agent(a) if a.job == job => Some(n.file.to_string()),
        _ => None,
    })
}

/// What a run does now, in the words of `plumb runs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doing {
    pub feature: String,
    pub is: String,
    pub seconds: u64,
}

impl Doing {
    pub fn new(r: &Run, live: bool) -> Doing {
        let is = match &r.state {
            State::Working if live => {
                let what = match r.phase {
                    Phase::Master => "The Master looks",
                    Phase::Build => "Building",
                    Phase::Check => "Checking",
                    Phase::Accept => "Accept",
                    Phase::Shape => "Shaping",
                };
                format!("{what} · {}", r.step)
            }
            State::Paused { until } if live => format!(
                "Paused by the usage limit, goes on in {}",
                time(until.saturating_sub(crate::store::now()))
            ),
            State::Working | State::Paused { .. } => "Broke off".into(),
            State::Asks(_) => "Asks you".into(),
            State::Stopped if !r.is_begun() && !r.by_pause => {
                "Stopped while the Master looked".into()
            }
            State::Stopped if r.by_pause => "Paused, goes on when you resume".into(),
            State::Stopped => "Stopped".into(),
            State::TimeUp => "Stopped at its time limit".into(),
            State::Refused { .. } => "Refused: it changes what you agreed".into(),
            State::Failed => "Failed its checks twice, waits for you".into(),
            State::Broke { .. } => "Broke".into(),
            State::Waiting if r.phase == Phase::Shape => "Waits for you to agree it".into(),
            State::Waiting => "Built, waits for you".into(),
            State::Held { .. } => "Held by the Master".into(),
            State::Merged { commit } => format!("Accepted as {commit}"),
        };
        Doing {
            feature: r.feature.clone(),
            is,
            seconds: r.seconds(),
        }
    }
}

impl std::fmt::Display for Doing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Doing { feature, is, .. } = self;
        write!(f, "{feature}  {is} · {}", time(self.seconds))
    }
}

/// `40 s`, `12 min` or `2 h 05 min`.
pub fn time(s: u64) -> String {
    match s {
        0..60 => format!("{s} s"),
        60..3600 => format!("{} min", s / 60),
        _ => format!("{} h {:02} min", s / 3600, s % 3600 / 60),
    }
}

/// The talks that are open, each under the ID that it's about now, and whether the Shaper is at it.
pub fn talks(store: &Store) -> Vec<(Run, bool)> {
    let open = shape::open(store).into_iter();
    open.map(|(mut r, t)| {
        let live = r.is_going() && store.is_live(&r);
        r.feature = t.about(&r).to_owned();
        (r, live)
    })
    .collect()
}

/// What each agent does now, beside its job: the runs that are in its hands. One that rests with
/// the owner, such as a build that waits to be accepted, is in nobody's.
pub fn now(store: &Store) -> Vec<(&'static str, Doing)> {
    let runs = store.all().into_iter();
    let live = |r: Run| {
        let live = r.is_going() && store.is_live(&r);
        (r, live)
    };
    let mut runs: Vec<(Run, bool)> = runs.map(live).collect();
    runs.extend(talks(store));
    runs.reverse();
    runs.iter()
        .filter(|(r, _)| {
            matches!(
                r.state,
                State::Working | State::Paused { .. } | State::Asks(_)
            )
        })
        .filter_map(|(r, live)| {
            let job = match r.phase {
                Phase::Master => "master",
                Phase::Build => "builder",
                Phase::Check => "validator",
                Phase::Shape => "shaper",
                Phase::Accept => return None,
            };
            Some((job, Doing::new(r, *live)))
        })
        .collect()
}

/// One thing the owner changes about an agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// None is Claude Code's own default.
    Model(Option<String>),
    /// As it's written in the file, like `45m`.
    Time(String),
    Tool(String, bool),
    Skill(String, bool),
    Server(String, bool),
}

impl Change {
    fn subject(&self, job: &str) -> String {
        let who = format!("the {}", title(job));
        match self {
            Change::Model(Some(m)) => format!("Run {who} on {m}"),
            Change::Model(None) => format!("Run {who} on the default model"),
            Change::Time(t) => format!("Give {who} {t}"),
            Change::Tool(t, true) => format!("Give {who} {t}"),
            Change::Tool(t, false) => format!("Take {t} from {who}"),
            Change::Skill(s, true) => format!("Give {who} the skill {s}"),
            Change::Skill(s, false) => format!("Take the skill {s} from {who}"),
            Change::Server(s, true) => format!("Give {who} the server {s}"),
            Change::Server(s, false) => format!("Take the server {s} from {who}"),
        }
    }
}

/// `builder` as a name: `Builder`.
pub fn title(job: &str) -> String {
    let mut c = job.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Changes one line of the agent's file, and commits it on `main` (AGENTS-2). An agent without a
/// file gets one that says only what was changed. When anything fails the file is as it was.
pub fn set_up(store: &Store, job: &str, change: &Change) -> Result<(), String> {
    let _lock = store.lock()?;
    let repo = &store.repo;
    let main = git::main_branch(repo)?;
    owner::on_main(store, main)?;
    let ws = Workspace::open(repo).map_err(|e| e.to_string())?;
    let was = agent(&ws, job);
    let found = file(&ws, job);
    let new = found.is_none();
    let file = found.unwrap_or_else(|| format!("{}/agents/{job}.md", ws.config().root));
    let path = repo.join(&file);
    if new && path.exists() {
        return Err(format!("{file} can't be read. `plumb lint` says why."));
    }
    if !git::text(repo, &["status", "--porcelain", "--", &file])?.is_empty() {
        return Err(format!(
            "{file} has changes that aren't committed. Commit or undo them first, because this is committed there."
        ));
    }
    let before = match ws.text(&file) {
        Some(t) => t.to_owned(),
        None => format!(
            "---\nid: AGENT-{}\njob: {job}\n---\n\n# {}\n",
            job.to_uppercase(),
            title(job)
        ),
    };
    let names = |l: &[Skill]| -> Vec<String> { l.iter().map(|s| s.name.clone()).collect() };
    let mut want = was.clone();
    let put = |l: &mut Vec<String>, item: &str, on: bool| {
        l.retain(|i| i != item);
        if on {
            l.push(item.to_owned());
        }
    };
    let after = match change {
        Change::Model(m) => {
            want.model.clone_from(m);
            patch::set_key(&before, "model", m.as_deref())
        }
        Change::Time(t) => {
            want.seconds = AgentData::seconds(t).ok_or(format!("{t} isn't a time"))?;
            patch::set_key(&before, "time", Some(t))
        }
        Change::Tool(t, on) => {
            put(&mut want.tools, t, *on);
            patch::set_in_list(&before, "tools", &was.tools, t, *on)
        }
        Change::Skill(s, on) => {
            // Only the skills there are count: a file that says nothing can mean all of them.
            let now = match &was.skills {
                Some(l) => l.clone(),
                None => names(&kit::skills(repo, main)?)
                    .into_iter()
                    .filter(|s| was.has_skill(s))
                    .collect(),
            };
            let mut list = now.clone();
            put(&mut list, s, *on);
            want.skills = Some(list);
            patch::set_in_list(&before, "skills", &now, s, *on)
        }
        Change::Server(s, on) => {
            put(&mut want.servers, s, *on);
            patch::set_in_list(&before, "servers", &was.servers, s, *on)
        }
    };
    let after = after.ok_or(format!("{file} has no settings between --- lines"))?;
    if after == before {
        return Ok(());
    }

    // Read back before it's written: what the next run would read has to be what was asked.
    let errors = ws.graph().error_count();
    let mut with = ws;
    with.update(&file, Some(after.clone()));
    if with.graph().error_count() > errors || agent(&with, job) != want {
        return Err(format!(
            "{file} is written in a way that Plumb can't change. Change it by hand."
        ));
    }
    let io = |e: std::io::Error| format!("{file}: {e}");
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    std::fs::write(&path, after).map_err(io)?;
    let subject = change.subject(job);
    let done = git::text(repo, &["add", "--", &file]).and_then(|_| {
        git::text(
            repo,
            &["commit", "-q", "-m", &subject, "--only", "--", &file],
        )
    });
    if let Err(e) = done {
        let _ = git::text(repo, &["reset", "-q", "--", &file]);
        let _ = if new {
            std::fs::remove_file(&path)
        } else {
            std::fs::write(&path, before)
        };
        return Err(format!("it can't be committed, so nothing changed: {e}"));
    }
    Ok(())
}
