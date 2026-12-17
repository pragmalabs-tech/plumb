//! What is known about each run, kept outside the repo next to the app's layout state
//! (docs/factory.md). One folder per run: `run.json`, the owner's words and the logs.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use plumb_core::model::{NodeData, Stage};
use plumb_core::{Graph, stage};
use serde::{Deserialize, Serialize};

use crate::check::Checked;
use crate::{git, proc, shape};

/// Every step of a run, one on a line.
const STEPS: &str = "steps.jsonl";
/// The folder of the talks, among the runs.
const TALKS: &str = "talks";

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The Master looks at what is ready. Nothing is begun yet (MASTER-1).
    Master,
    Build,
    /// The checks, then the Validator.
    Check,
    /// Proven; the owner is next.
    Accept,
    /// The Shaper talks with the owner about what it will be. Nothing is built (SHAPE-1).
    Shape,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "is")]
pub enum State {
    Working,
    /// The Builder needs a what or a why from the owner (RUN-5).
    Asks(Question),
    /// The plan's usage limit is reached; work goes on at `until` (RUN-6).
    Paused {
        until: u64,
    },
    /// By the owner.
    Stopped,
    TimeUp,
    /// The branch moves the goalposts (RUN-3).
    Refused {
        why: String,
    },
    /// The checks failed twice (VERIFY-3). The results are in `tries`.
    Failed,
    /// `claude` ended without an answer, more than once.
    Broke {
        why: String,
    },
    /// Nothing more for an agent to do: the owner is next.
    Waiting,
    /// The Master holds it, so nothing was begun. `then` is the run that went ahead instead.
    Held {
        why: String,
        then: Option<String>,
    },
    /// Accepted: merged into `main` as this commit (ACCEPT-1).
    Merged {
        commit: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub spec: String,
    pub question: String,
    pub suggestion: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub feature: String,
    pub title: String,
    /// 1 for the feature's first run.
    pub n: u32,
    /// The owner asked for this feature, so no other is built instead.
    #[serde(default)]
    pub named: bool,
    pub phase: Phase,
    pub state: State,
    /// What the agent is doing now.
    pub step: String,
    /// The commit of `main` that the branch has in it. Specs, agents and checks are read there.
    pub base: String,
    pub started: u64,
    /// Seconds worked before the current stretch.
    pub worked: u64,
    /// When the current stretch began, while an agent works.
    pub since: Option<u64>,
    /// When the agent was last heard from. After a crash, the stretch ended here.
    pub heard: u64,
    /// `worked` when the time limit last began: going on by hand gives it the full time again.
    pub limit_from: u64,
    /// Claude Code's own session, to go on with instead of starting over.
    pub session: Option<String>,
    /// What the Builder is told next, beside the specs.
    pub tell: Vec<String>,
    /// What the owner said each time they sent it back, as typed (ACCEPT-2).
    #[serde(default)]
    pub words: Vec<String>,
    /// The commit that was checked. Only that one can be accepted.
    #[serde(default)]
    pub checked: String,
    /// The results of each time it was checked since the owner last had a say, newest last.
    #[serde(default)]
    pub tries: Vec<Vec<Checked>>,
    /// It was stopped by a pause, so Resume goes on with it (DESK-4).
    #[serde(default)]
    pub by_pause: bool,
}

impl Run {
    pub fn name(&self) -> String {
        let name = format!("{}.{}", self.feature, self.n);
        // Apart from the builds, so that nothing takes one for the other.
        match self.phase {
            Phase::Shape => format!("{TALKS}/{name}"),
            _ => name,
        }
    }

    pub fn branch(&self) -> String {
        format!("plumb/{}", self.feature)
    }

    /// False while the Master looks, and for what it held: there is no work to go on with.
    pub fn is_begun(&self) -> bool {
        self.phase != Phase::Master
    }

    pub fn is_open(&self) -> bool {
        self.is_begun() && !matches!(self.state, State::Merged { .. })
    }

    /// The worker is at it, or was when it broke off.
    pub fn is_going(&self) -> bool {
        matches!(self.state, State::Working | State::Paused { .. })
    }

    pub fn seconds(&self) -> u64 {
        self.worked + self.since.map_or(0, |s| now().saturating_sub(s))
    }

    /// Closes a stretch of work that took `seconds`.
    pub fn rest(&mut self, state: State, seconds: u64) {
        self.worked += seconds;
        self.since = None;
        self.state = state;
    }
}

/// One thing that was done in a run: what an agent did, or a check that ran (PAGE-2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub phase: Phase,
    pub text: String,
}

/// A feature the Master held, and whether the owner has lifted that.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold {
    pub why: String,
    /// The owner's word is the last: the Master isn't asked about this feature again until it's
    /// accepted.
    pub lifted: bool,
    /// Every feature that was done when it was held. Another one that is done since may be what it
    /// waited for (DESK-8).
    #[serde(default)]
    pub done: BTreeSet<String>,
}

/// Every feature that is done, by its ID.
pub(crate) fn done(g: &Graph) -> BTreeSet<String> {
    let done = g.nodes.iter().filter(|n| match &n.data {
        NodeData::Feature(f) => f.stage == Stage::Done,
        _ => false,
    });
    done.map(|n| n.id.to_string()).collect()
}

/// The runs of one repo.
pub struct Store {
    pub repo: PathBuf,
    runs: PathBuf,
    copies: PathBuf,
}

impl Store {
    pub fn open(path: &Path) -> Result<Store, String> {
        Store::with(path, folders()?)
    }

    /// With everything kept in `state`, as `PLUMB_STATE_DIR` does.
    pub fn open_in(path: &Path, state: &Path) -> Result<Store, String> {
        Store::with(path, inside(state))
    }

    fn with(path: &Path, (runs, copies): (PathBuf, PathBuf)) -> Result<Store, String> {
        let repo = path
            .canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let top = git::text(&repo, &["rev-parse", "--show-toplevel"])
            .map_err(|_| format!("{} isn't a git repo", repo.display()))?;
        if Path::new(&top).canonicalize().ok().as_ref() != Some(&repo) {
            return Err(format!("agents need the top folder of the repo, {top}"));
        }
        let name = repo.file_name().unwrap_or_default().to_string_lossy();
        let hash = plumb_core::foundation::short_hash(&repo.display().to_string());
        let key = format!("{name}-{hash}");
        Ok(Store {
            runs: runs.join(&key),
            copies: copies.join(&key),
            repo,
        })
    }

    /// Held while a run is chosen and started, so two can't start at once.
    pub fn lock(&self) -> Result<File, String> {
        for d in [&self.runs, &self.copies] {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        let p = self.runs.join("lock");
        let f = File::create(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        f.lock().map_err(|e| format!("{}: {e}", p.display()))?;
        Ok(f)
    }

    /// Where everything about the repo's runs is kept.
    pub(crate) fn folder(&self) -> &Path {
        &self.runs
    }

    /// Where a run keeps its record and logs.
    pub fn dir(&self, run: &Run) -> PathBuf {
        self.runs.join(run.name())
    }

    /// The feature's own copy of the repo.
    pub fn copy(&self, feature: &str) -> PathBuf {
        self.copies.join(feature)
    }

    /// The copy that a run works in.
    pub fn copy_of(&self, run: &Run) -> PathBuf {
        match run.phase {
            Phase::Shape => self.copies.join(".talks").join(&run.feature),
            _ => self.copy(&run.feature),
        }
    }

    /// Every build, the oldest first.
    pub fn all(&self) -> Vec<Run> {
        self.under("")
    }

    /// Every talk with the Shaper, the oldest first, also the ones that are over.
    pub fn talks(&self) -> Vec<Run> {
        self.under(&format!("{TALKS}/"))
    }

    fn under(&self, folder: &str) -> Vec<Run> {
        let dirs = std::fs::read_dir(self.runs.join(folder));
        let dirs = dirs.into_iter().flatten().flatten();
        let name = |d: std::fs::DirEntry| format!("{folder}{}", d.file_name().to_string_lossy());
        let mut out: Vec<Run> = dirs.filter_map(|d| self.load(&name(d)).ok()).collect();
        out.sort_by(|a, b| (a.started, &a.feature, a.n).cmp(&(b.started, &b.feature, b.n)));
        out
    }

    pub fn load(&self, name: &str) -> Result<Run, String> {
        let p = self.runs.join(name).join("run.json");
        let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))
    }

    pub fn save(&self, run: &Run) -> Result<(), String> {
        write(&self.dir(run), "run.json", run)
    }

    /// Writes down what the run does now, after what it did before.
    pub fn step(&self, run: &mut Run, text: String) -> Result<(), String> {
        let p = self.dir(run).join(STEPS);
        let step = Step {
            phase: run.phase,
            text: text.clone(),
        };
        let line = serde_json::to_string(&step).map_err(|e| e.to_string())?;
        File::options()
            .create(true)
            .append(true)
            .open(&p)
            .and_then(|mut f| f.write_all(format!("{line}\n").as_bytes()))
            .map_err(|e| format!("{}: {e}", p.display()))?;
        run.step = text;
        run.heard = now();
        self.save(run)
    }

    /// The steps of what the run is at now, the newest last: the build's or the check's, and after
    /// it was sent back only those since then.
    pub fn steps(&self, run: &Run) -> Vec<String> {
        let text = std::fs::read_to_string(self.dir(run).join(STEPS)).unwrap_or_default();
        // A line that is half written yet is left out.
        let all = text
            .lines()
            .rev()
            .filter_map(|l| serde_json::from_str::<Step>(l).ok());
        let mut out: Vec<String> = all
            .take_while(|s| s.phase == run.phase)
            .map(|s| s.text)
            .collect();
        out.reverse();
        out
    }

    /// The newest run of a feature.
    pub fn last(&self, feature: &str) -> Option<Run> {
        self.all().into_iter().rev().find(|r| r.feature == feature)
    }

    /// The run of a feature that has begun and isn't merged.
    pub fn of(&self, feature: &str) -> Option<Run> {
        self.last(feature).filter(Run::is_open)
    }

    /// Every hold, lifted ones too. One that can't be read is an error, never "nothing is held".
    pub fn holds(&self) -> Result<BTreeMap<String, Hold>, String> {
        let p = self.runs.join("holds.json");
        let text = match std::fs::read_to_string(&p) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
            t => t.map_err(|e| format!("{}: {e}", p.display()))?,
        };
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))
    }

    /// Call it with the lock held.
    pub fn save_holds(&self, holds: &BTreeMap<String, Hold>) -> Result<(), String> {
        write(&self.runs, "holds.json", holds)
    }

    /// Puts what is being discussed over what the files say, then what the Master holds, then the
    /// open runs.
    pub fn overlay(&self, g: &mut Graph) -> Result<(), String> {
        self.overlay_with(g, &self.all())
    }

    /// The same, for runs that are already read.
    pub fn overlay_with(&self, g: &mut Graph, runs: &[Run]) -> Result<(), String> {
        self.over(g, runs, |_| true)
    }

    /// The same without the holds that the Master has to look at again, because something was done
    /// since (DESK-8). What is ready then may be started, and the Master looks first.
    pub fn overlay_due(&self, g: &mut Graph, runs: &[Run]) -> Result<(), String> {
        let done = done(g);
        self.over(g, runs, |h| done.is_subset(&h.done))
    }

    fn over(
        &self,
        g: &mut Graph,
        runs: &[Run],
        stays: impl Fn(&Hold) -> bool,
    ) -> Result<(), String> {
        let talks = shape::open(self).into_iter().filter_map(|(_, t)| t.feature);
        stage::with_talks(g, &talks.collect());
        let holds = self.holds()?.into_iter();
        let holds = holds.filter(|(_, h)| !h.lifted && stays(h));
        stage::with_holds(g, &holds.map(|(id, h)| (id, h.why)).collect());
        stage::with_runs(g, &stages(runs));
        Ok(())
    }

    /// The process that works on a run, and all it has started.
    pub fn processes(&self, run: &Run) -> proc::Seen {
        let d = self.dir(run);
        let mut seen = proc::load(&d.join("worker"));
        seen.extend(proc::load(&d.join("pids")));
        seen
    }

    pub fn is_live(&self, run: &Run) -> bool {
        proc::load(&self.dir(run).join("worker"))
            .iter()
            .any(|(p, s)| proc::started(*p).as_ref() == Some(s))
    }
}

/// The stage of every feature with an open run, for `stage::with_runs` (VERIFY-4).
fn stages(runs: &[Run]) -> BTreeMap<String, Stage> {
    let at = |r: &Run| match r.phase {
        Phase::Master | Phase::Build => Stage::Executing,
        Phase::Shape => Stage::Discussion,
        Phase::Check => Stage::Checking,
        Phase::Accept => Stage::Accept,
    };
    let open = runs.iter().filter(|r| r.is_open());
    open.map(|r| (r.feature.clone(), at(r))).collect()
}

/// Written beside and moved into place, so a crash never leaves half a record.
pub(crate) fn write(dir: &Path, name: &str, what: &impl Serialize) -> Result<(), String> {
    let (tmp, p) = (dir.join(format!("{name}.new")), dir.join(name));
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&tmp, serde_json::to_vec_pretty(what)?))
        .and_then(|()| std::fs::rename(&tmp, &p))
        .map_err(|e| format!("{}: {e}", p.display()))
}

fn inside(state: &Path) -> (PathBuf, PathBuf) {
    (state.join("runs"), state.join("builds"))
}

/// The folders for runs and for copies. A copy isn't next to the runs on a Mac, because many
/// build tools fail in a path with a space, as in "Application Support".
fn folders() -> Result<(PathBuf, PathBuf), String> {
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    if let Some(d) = var("PLUMB_STATE_DIR") {
        return Ok(inside(&d));
    }
    let home = var("HOME").ok_or("HOME isn't set")?;
    let state = if cfg!(target_os = "macos") {
        home.join("Library/Application Support/Plumb")
    } else {
        var("XDG_STATE_HOME").map_or_else(|| home.join(".local/state/plumb"), |x| x.join("plumb"))
    };
    Ok((state.join("runs"), home.join(".plumb/builds")))
}
