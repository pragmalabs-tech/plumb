//! SHAPE: the owner discusses an idea or a feature with the Shaper until it's decided.
//!
//! The Shaper works like any agent, in its own copy of the repo. What it writes is only used when
//! it's one feature's file that names a goal and a check for each spec and brings no new error.
//! Then it's put in the owner's checkout, where every view shows it, and stays uncommitted until
//! the owner agrees it. `main` is as it was until then, and what is merged until they accept the
//! new version.

use std::collections::BTreeSet;
use std::path::Path;

use plumb_core::model::{Id, Issue, NodeData, Severity, Stage};
use plumb_core::{Workspace, diff, patch};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::goalposts::block;
use crate::owner::{Started, add_rows, ledger, on_main, send};
use crate::store::{Phase, Question, Run, State, Store, now, write};
use crate::{agent, git, proc, prompt, worker};

/// An answer that can't be used goes back this often before the owner hears of it.
const TRIES: usize = 3;
const LEDGER: &str = "# Ledger\n\n| Spec | Status | Since | Evidence |\n|---|---|---|---|\n";

/// What is said in one talk, beside its `run.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Talk {
    /// The idea it began with.
    pub idea: Option<String>,
    /// The feature it's about. None until the idea has become one.
    pub feature: Option<String>,
    /// The feature's file.
    pub file: Option<String>,
    /// The file was made in this talk, so nothing is on `main` yet.
    pub made: bool,
    /// Everything in it was agreed before this talk opened it again (SHAPE-5).
    pub reopened: bool,
    /// The file as it was before the talk.
    pub was: String,
    /// The file as the owner last saw it. None before there was one.
    pub looked: Option<String>,
    pub said: Vec<Said>,
    pub asks: Option<Asks>,
    /// What isn't as the owner last saw it (SHAPE-3).
    pub changes: Vec<Change>,
    /// Agreed, dropped or left as it was.
    pub over: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    pub by_owner: bool,
    pub words: String,
}

/// One question, with a few answers to pick from (SHAPE-2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asks {
    pub question: String,
    pub choices: Vec<Pick>,
    /// Which of them the Shaper would take.
    pub recommended: usize,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub label: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub spec: String,
    pub parts: Vec<Part>,
    pub why: String,
}

/// A part of a spec that changed: its text, or one of its fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub name: String,
    pub before: String,
    pub now: String,
}

impl Talk {
    fn load(store: &Store, run: &Run) -> Result<Talk, String> {
        let p = store.dir(run).join("talk.json");
        let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))
    }

    fn save(&self, store: &Store, run: &Run) -> Result<(), String> {
        write(&store.dir(run), "talk.json", self)
    }

    /// The idea's or the feature's ID, whichever it has got to.
    pub fn about<'a>(&'a self, run: &'a Run) -> &'a str {
        self.feature.as_deref().unwrap_or(&run.feature)
    }
}

/// Every talk that isn't over, the oldest first.
pub fn open(store: &Store) -> Vec<(Run, Talk)> {
    let talks = store.talks().into_iter();
    let talks = talks.filter_map(|r| Talk::load(store, &r).ok().map(|t| (r, t)));
    talks.filter(|(_, t)| !t.over).collect()
}

/// The open talk about an idea or a feature.
pub fn talk(store: &Store, id: &str) -> Option<(Run, Talk)> {
    let mut all = open(store).into_iter().rev();
    all.find(|(r, t)| r.feature == id || t.feature.as_deref() == Some(id))
}

fn read(store: &Store, file: &str) -> Result<String, String> {
    std::fs::read_to_string(store.repo.join(file)).map_err(|e| format!("{file}: {e}"))
}

fn put(store: &Store, file: &str, text: &str) -> Result<(), String> {
    let p = store.repo.join(file);
    let dir = p.parent().map_or(Ok(()), std::fs::create_dir_all);
    dir.and_then(|()| std::fs::write(&p, text))
        .map_err(|e| format!("{file}: {e}"))
}

fn workspace(store: &Store) -> Result<Workspace, String> {
    Workspace::open(&store.repo).map_err(|e| e.to_string())
}

/// What the owner says goes to the Shaper, as typed. It begins the talk, or goes on with it
/// (SHAPE-1). An answer to its question is said the same way (SHAPE-2).
pub fn discuss(store: &Store, id: &str, words: &str, plumb: &Path) -> Result<Started, String> {
    let _lock = store.lock()?;
    store.may_start()?;
    if words.trim().is_empty() {
        return Err("say something first".into());
    }
    on_main(store, git::main_branch(&store.repo)?)?;
    let (mut run, mut talk, again) = match talk(store, id) {
        Some((r, t)) => (r, t, true),
        None => {
            let (r, t) = begin(store, id)?;
            (r, t, false)
        }
    };
    if run.is_going() && store.is_live(&run) {
        return Err(format!(
            "The Shaper is still at work on {}. Wait for it, or stop it.",
            talk.about(&run)
        ));
    }
    let told = match &talk.asks {
        Some(q) => format!("You asked: {}\n\nThe owner answered: {words}", q.question),
        None => format!("The owner says: {words}"),
    };
    run.tell.push(told);
    if let Some(q) = talk.asks.take() {
        talk.said.push(Said {
            by_owner: false,
            words: q.question,
        });
    }
    talk.said.push(Said {
        by_owner: true,
        words: words.to_owned(),
    });
    // Who answers has looked at what is there.
    talk.look(store)?;
    start(store, &mut run, &talk, again, plumb)
}

/// Lets a talk go on that broke off, was stopped or ran out of time.
pub fn go_on(store: &Store, id: &str, plumb: &Path) -> Result<Started, String> {
    let _lock = store.lock()?;
    store.may_start()?;
    let (mut run, talk) = talk(store, id).ok_or(format!("{id} isn't being discussed"))?;
    if store.is_live(&run) || matches!(run.state, State::Asks(_) | State::Waiting) {
        return Err(format!("{id} doesn't need to go on"));
    }
    start(store, &mut run, &talk, true, plumb)
}

fn start(
    store: &Store,
    run: &mut Run,
    talk: &Talk,
    again: bool,
    plumb: &Path,
) -> Result<Started, String> {
    // A crash can leave the agent running with nobody listening.
    proc::end(&mut store.processes(run));
    if let Some(s) = run.since {
        run.rest(State::Working, run.heard.saturating_sub(s));
    }
    run.limit_from = run.worked;
    run.step = "Starting".into();
    talk.save(store, run)?;
    let worker = send(store, run, plumb)?;
    Ok(Started {
        run: run.clone(),
        worker,
        again,
    })
}

fn begin(store: &Store, id: &str) -> Result<(Run, Talk), String> {
    let ws = workspace(store)?;
    let n = ws.graph().node(id).ok_or(format!("there is no {id}"))?;
    let mut talk = Talk::default();
    match &n.data {
        NodeData::Idea(i) => {
            if let Some(f) = &i.became {
                return Err(format!("{id} became {f}. Discuss that."));
            }
            if i.dropped.is_some() {
                return Err(format!("{id} was dropped"));
            }
            talk.idea = Some(id.to_owned());
        }
        NodeData::Feature(f) => {
            if let Some(r) = store.last(id)
                && (r.is_open() || r.is_going() && store.is_live(&r))
            {
                return Err(format!(
                    "{id} is being built, so it can't be discussed now. Accept it first, or send it back with what should be different."
                ));
            }
            talk.feature = Some(id.to_owned());
            talk.file = Some(n.file.to_string());
            talk.reopened = !matches!(f.stage, Stage::Idea | Stage::Discussion);
            talk.was = ws.text(&n.file).unwrap_or("").to_owned();
        }
        _ => return Err(format!("{id} isn't an idea or a feature")),
    }
    let before = store.talks().iter().filter(|r| r.feature == id).count();
    let run = Run {
        feature: id.to_owned(),
        title: n.title.clone().unwrap_or_default(),
        n: 1 + before as u32,
        named: true,
        phase: Phase::Shape,
        state: State::Working,
        step: String::new(),
        base: String::new(),
        started: now(),
        worked: 0,
        since: None,
        heard: now(),
        limit_from: 0,
        session: None,
        tell: Vec::new(),
        words: Vec::new(),
        checked: String::new(),
        tries: Vec::new(),
        by_pause: false,
    };
    Ok((run, talk))
}

impl Talk {
    /// The owner has seen what is there now.
    fn look(&mut self, store: &Store) -> Result<(), String> {
        self.changes.clear();
        if let Some(f) = &self.file {
            self.looked = Some(read(store, f)?);
        }
        Ok(())
    }
}

/// The owner has looked at what changed, so it isn't shown again (SHAPE-3).
pub fn looked(store: &Store, id: &str) -> Result<(), String> {
    let _lock = store.lock()?;
    match talk(store, id) {
        // While the Shaper works the owner hasn't seen yet what it will write.
        Some((run, mut talk)) if !run.is_going() && !talk.changes.is_empty() => {
            talk.look(store)?;
            talk.save(store, &run)
        }
        _ => Ok(()),
    }
}

/// What the Shaper gave that can be used.
struct Draft {
    says: String,
    asks: Option<Asks>,
    /// The feature's ID, its file and the new text. None when it wrote nothing.
    wrote: Option<(String, String, String)>,
    changes: Vec<Change>,
}

/// One turn of the Shaper, in the background process: from what the owner said to a draft or a
/// question.
pub(crate) fn turn(store: &Store, run: &mut Run) -> Result<(), String> {
    let talk = Talk::load(store, run)?;
    let copy = store.copy_of(run);
    let from = lay_out(store, run, &copy)?;
    let shaper = agent::agent(&git::workspace_at(&copy, &run.base)?, "shaper");
    let before = Workspace::open(&copy).map_err(|e| e.to_string())?;
    let mut why = String::new();
    for _ in 0..TRIES {
        let answer = worker::ask(store, run, &shaper, &copy, prompt::shaper_answer(), |run| {
            prompt::shaper(&before, run, &talk, &shaper)
        })?;
        let Some(answer) = answer else {
            return Ok(());
        };
        match judge(&copy, &from, &before, &talk, &answer) {
            Ok(draft) => return lay_down(store, run, &before, draft),
            Err(e) => {
                run.tell.push(format!(
                    "The owner hasn't seen it, because it can't be used yet:\n\n{e}\n\nPut that right, and answer again."
                ));
                why = e;
            }
        }
    }
    run.rest(State::Broke { why }, 0);
    Ok(())
}

/// A new copy of `main` with the intent as it is in the owner's checkout, so that a draft which
/// isn't agreed yet is in it. Gives the commit to compare with.
fn lay_out(store: &Store, run: &mut Run, copy: &Path) -> Result<String, String> {
    let _lock = store.lock()?;
    let _ = std::fs::remove_dir_all(copy);
    if let Some(p) = copy.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    git::copy(&store.repo, git::main_branch(&store.repo)?, copy)?;
    run.base = git::sha(copy, "HEAD")?;
    let root = workspace(store)?.config().root.clone();
    let _ = std::fs::remove_dir_all(copy.join(&root));
    copy_dir(&store.repo.join(&root), &copy.join(&root))
        .map_err(|e| format!("{}: {e}", copy.display()))?;
    git::commit_rest(copy, "What isn't agreed yet")?;
    git::sha(copy, "HEAD")
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let (kind, to) = (e.file_type()?, to.join(e.file_name()));
        if kind.is_dir() {
            copy_dir(&e.path(), &to)?;
        } else if kind.is_file() {
            std::fs::copy(e.path(), to)?;
        }
    }
    Ok(())
}

/// Whether what it wrote and said can be shown to the owner. Anything but the feature's own file is
/// put back first: it can't delete what it made.
fn judge(
    copy: &Path,
    from: &str,
    before: &Workspace,
    talk: &Talk,
    answer: &Value,
) -> Result<Draft, String> {
    let s = |v: &Value| v.as_str().unwrap_or("").trim().to_owned();
    let features = format!("{}/features/", before.config().root);
    let is_new = |f: &str| f.starts_with(&features) && f.ends_with(".md") && !exists(before, f);
    let changed = git::since(copy, from)?;
    let file = match &talk.file {
        Some(f) => Some(f.clone()),
        None => {
            let new: Vec<&String> = changed.iter().filter(|f| is_new(f)).collect();
            let ws = Workspace::open(copy).map_err(|e| e.to_string())?;
            let id = s(&answer["feature"]);
            let named = ws.graph().node(&id).map(|n| n.file.to_string());
            match new.as_slice() {
                [] => None,
                [one] => Some((*one).clone()),
                all => all
                    .iter()
                    .find(|f| Some(f.as_str()) == named.as_deref())
                    .map(|f| (*f).clone()),
            }
        }
    };
    let mut strays = Vec::new();
    for f in changed.iter().filter(|f| Some(*f) != file.as_ref()) {
        git::put_back(copy, from, f)?;
        strays.push(f.as_str());
    }

    let says = s(&answer["says"]);
    let asks = question(&answer["question"])?;
    let wrote = file.filter(|f| changed.contains(f));
    let Some(file) = wrote else {
        // Without a goal there is no feature, so then it can only ask.
        if asks.is_none() && talk.file.is_none() {
            return Err("There is no feature yet. Write its file, or ask the owner which goal the idea serves.".into());
        }
        if asks.is_none() && says.is_empty() {
            return Err("You changed nothing and said nothing.".into());
        }
        return Ok(Draft {
            says,
            asks,
            wrote: None,
            changes: vec![],
        });
    };

    let mut wrong = Vec::new();
    let after = Workspace::open(copy).map_err(|e| e.to_string())?;
    let text = after.text(&file).ok_or(format!("{file} is gone"))?;
    let g = after.graph();
    let had: BTreeSet<_> = errors(before).map(key).collect();
    for i in errors(&after).filter(|i| !had.contains(&key(i))) {
        wrong.push(at(i));
    }
    let node = g.nodes.iter().find_map(|n| match &n.data {
        NodeData::Feature(f) if *n.file == *file => Some((n.id.to_string(), f)),
        _ => None,
    });
    let Some((id, feature)) = node else {
        wrong.insert(
            0,
            format!("{file} isn't a feature's file that Plumb can read."),
        );
        return Err(wrong.join("\n"));
    };
    if talk.feature.as_ref().is_some_and(|f| *f != id) {
        wrong.push(format!(
            "{file} has another ID. Keep {}.",
            talk.about_feature()
        ));
    }
    if feature.goals.is_empty() {
        wrong.push(format!(
            "{id} names no goal. A feature serves a goal that is there."
        ));
    }
    let mut specs = 0;
    for n in &g.nodes {
        let NodeData::Spec(s) = &n.data else {
            continue;
        };
        if *s.feature != *id || s.retired {
            continue;
        }
        specs += 1;
        let same = block(before, &n.id).map(|b| b.2) == block(&after, &n.id).map(|b| b.2);
        if same {
            continue;
        }
        if s.done_when.is_none() {
            wrong.push(format!("{} has no `Done when:`.", n.id));
        }
        if s.checks.is_empty() {
            wrong.push(format!("{} has no `Checked by:`.", n.id));
        }
    }
    if specs == 0 {
        wrong.push(format!("{id} has no specs."));
    }
    let first = before.status_order().into_iter().next();
    for n in &before.graph().nodes {
        if let NodeData::Spec(s) = &n.data
            && *s.feature == *id
            && Some(&*s.status) != first.as_deref()
            && g.node(&n.id).is_none()
        {
            wrong.push(format!(
                "{} is gone. The owner agreed it once, so move it under ## Retired with the reason.",
                n.id
            ));
        }
    }

    // Beside what the owner last saw. The first draft is all new, so there is nothing to show.
    let mut changes = Vec::new();
    if talk.looked.is_some() {
        let said = answer["changes"].as_array();
        for (spec, parts) in diff::changed_specs(before, &after, &id) {
            let mut said = said.into_iter().flatten();
            let why = said.rfind(|c| c["spec"] == *spec);
            let why = why.map(|c| s(&c["why"])).unwrap_or_default();
            if why.is_empty() {
                wrong.push(format!(
                    "{spec} changed, and `changes` doesn't say why in one sentence."
                ));
            }
            changes.push(Change {
                spec,
                parts: parts.into_iter().map(Part::from).collect(),
                why,
            });
        }
    }
    if !wrong.is_empty() {
        if !strays.is_empty() {
            wrong.push(format!(
                "You can change only {file}. These were put back: {}.",
                strays.join(", ")
            ));
        }
        return Err(wrong.join("\n"));
    }
    Ok(Draft {
        says,
        asks,
        wrote: Some((id, file, text.to_owned())),
        changes,
    })
}

impl Talk {
    fn about_feature(&self) -> &str {
        self.feature.as_deref().unwrap_or("it")
    }
}

impl From<diff::Field> for Part {
    fn from(f: diff::Field) -> Part {
        Part {
            name: f.name,
            before: f.before,
            now: f.now,
        }
    }
}

fn exists(ws: &Workspace, file: &str) -> bool {
    ws.text(file).is_some()
}

fn errors(ws: &Workspace) -> impl Iterator<Item = &Issue> {
    let all = ws.graph().issues.iter();
    all.filter(|i| !i.ignored && i.severity == Severity::Error)
}

/// An issue without its line, which moves when something above it changes.
fn key(i: &Issue) -> (&str, &str, &str, &[Id]) {
    (i.code.as_str(), &i.file, &i.message, &i.ids)
}

fn at(i: &Issue) -> String {
    format!("{}:{}: {}", i.file, i.pos.line, i.message)
}

/// SHAPE-2: one question, a few answers, and which of them it would take.
fn question(v: &Value) -> Result<Option<Asks>, String> {
    if v.is_null() {
        return Ok(None);
    }
    let s = |v: &Value| v.as_str().unwrap_or("").trim().to_owned();
    let choices: Vec<Pick> = v["choices"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| Pick {
            label: s(&c["label"]),
            note: s(&c["note"]),
        })
        .collect();
    let first = v["recommended"].as_u64().unwrap_or(0) as usize;
    let a = Asks {
        question: s(&v["question"]),
        why: s(&v["why"]),
        recommended: first.saturating_sub(1),
        choices,
    };
    let wrong = if a.question.is_empty() {
        "The question is empty."
    } else if !(2..=4).contains(&a.choices.len()) || a.choices.iter().any(|c| c.label.is_empty()) {
        "A question has two to four choices, each with a label."
    } else if first == 0 || first > a.choices.len() {
        "`recommended` is the number of one of the choices, from 1."
    } else if a.why.is_empty() {
        "Say why you recommend that choice."
    } else {
        return Ok(Some(a));
    };
    Err(wrong.into())
}

/// Puts the draft in the owner's checkout, and the talk at rest until they say something.
fn lay_down(store: &Store, run: &mut Run, before: &Workspace, draft: Draft) -> Result<(), String> {
    let _lock = store.lock()?;
    let mut talk = Talk::load(store, run)?;
    if let Some((id, file, text)) = draft.wrote {
        let is = std::fs::read_to_string(store.repo.join(&file)).ok();
        if is.as_deref() != before.text(&file) {
            return Err(format!(
                "{file} was changed while the Shaper worked on it, so its version isn't used. Go on, and it starts from yours."
            ));
        }
        put(store, &file, &text)?;
        if talk.feature.is_none() {
            talk.made = true;
            talk.feature = Some(id.clone());
            talk.file = Some(file.clone());
            if let Some(idea) = &talk.idea {
                let done = became(store, idea, &id);
                if let Err(e) = done {
                    let _ = std::fs::remove_file(store.repo.join(&file));
                    return Err(e);
                }
            }
        }
        let ws = workspace(store)?;
        let title = ws.graph().node(&id).and_then(|n| n.title.clone());
        run.title = title.unwrap_or_default();
        talk.changes = draft.changes;
    }
    if !draft.says.is_empty() {
        talk.said.push(Said {
            by_owner: false,
            words: draft.says,
        });
    }
    let state = match &draft.asks {
        Some(q) => State::Asks(Question {
            spec: String::new(),
            question: q.question.clone(),
            suggestion: q
                .choices
                .get(q.recommended)
                .map_or_else(String::new, |c| c.label.clone()),
        }),
        None => State::Waiting,
    };
    talk.asks = draft.asks;
    talk.save(store, run)?;
    run.rest(state, 0);
    // Before the lock is let go, so nobody sees the one without the other.
    store.save(run)
}

/// The idea's file, and its text with what became of it.
fn became(store: &Store, idea: &str, feature: &str) -> Result<(), String> {
    let ws = workspace(store)?;
    let file = idea_file(&ws, idea).ok_or(format!("{idea} is gone"))?;
    let text = patch::set_key(ws.text(&file).unwrap_or(""), "became", Some(feature));
    put(
        store,
        &file,
        &text.ok_or(format!("{file} has no settings"))?,
    )
}

fn idea_file(ws: &Workspace, idea: &str) -> Option<String> {
    let n = ws.graph().node(idea)?;
    matches!(n.data, NodeData::Idea(_)).then(|| n.file.to_string())
}

/// What Agree would do with a feature now (SHAPE-4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Agreeing {
    /// The specs that get an `agreed` row: those that have none, and those that don't say what was
    /// agreed any more. What was built and is as it was stays built.
    pub specs: Vec<String>,
    /// The errors lint would have in the feature once it's agreed. With one it can't be.
    pub errors: Vec<String>,
}

pub fn agreeing(store: &Store, feature: &str) -> Result<Agreeing, String> {
    let mut ws = workspace(store)?;
    let n = ws.graph().node(feature);
    let n = n.filter(|n| matches!(n.data, NodeData::Feature(_)));
    let file = n
        .ok_or(format!("there is no feature {feature}"))?
        .file
        .to_string();
    let main = git::text(&store.repo, &["show", &format!("HEAD:./{file}")]).unwrap_or_default();
    let main = Workspace::in_memory(&[(&*file, &*main)]);
    let order = ws.status_order();
    let place = |s: &str| order.iter().position(|o| o == s);
    let agreed = place("agreed").unwrap_or(1);
    let (mut all, mut specs) = (vec![feature.to_owned()], vec![]);
    for n in &ws.graph().nodes {
        let NodeData::Spec(s) = &n.data else {
            continue;
        };
        if *s.feature != *feature {
            continue;
        }
        all.push(n.id.to_string());
        let new = place(&s.status).unwrap_or(0) < agreed
            || block(&main, &n.id).map(|b| b.2) != block(&ws, &n.id).map(|b| b.2);
        if new && !s.retired && &*s.status != "retired" {
            specs.push(n.id.to_string());
        }
    }
    // Looked at with the rows in it: some errors are only there for what is agreed.
    let ledger = format!("{}/_foundation/status.md", ws.config().root);
    let text = ws.text(&ledger).unwrap_or(LEDGER);
    let text = add_rows(text, &rows(&specs, "2000-01-01", "0000000"));
    ws.update(&ledger, Some(text));
    let ours =
        |i: &&Issue| *i.file == *file || i.ids.iter().any(|x| all.iter().any(|a| **a == **x));
    let errors = errors(&ws).filter(ours).map(at).collect();
    Ok(Agreeing { specs, errors })
}

fn rows(specs: &[String], day: &str, commit: &str) -> String {
    let row = |s: &String| format!("| {s} | agreed | {day} | commit {commit} |\n");
    specs.iter().map(row).collect()
}

/// Commits the feature on `main`, then one `agreed` row for each of its specs that names that
/// commit (SHAPE-4). When anything fails, nothing is committed.
pub fn agree(store: &Store, feature: &str) -> Result<Vec<String>, String> {
    let _lock = store.lock()?;
    let repo = &store.repo;
    on_main(store, git::main_branch(repo)?)?;
    let open = talk(store, feature);
    if let Some((run, t)) = &open {
        if run.is_going() && store.is_live(run) {
            return Err(format!("The Shaper is still at work on {feature}"));
        }
        if let Some(q) = &t.asks {
            return Err(format!("{feature} has a question for you: {}", q.question));
        }
    }
    let Agreeing { specs, errors } = agreeing(store, feature)?;
    if !errors.is_empty() {
        return Err(format!(
            "it can't be agreed while lint has an error in it:\n{}",
            errors.join("\n")
        ));
    }
    let ws = workspace(store)?;
    let node = ws.graph().node(feature).ok_or("it's gone")?;
    let (file, title) = (
        node.file.to_string(),
        node.title.clone().unwrap_or_default(),
    );
    let status = |f: &str| git::text(repo, &["status", "--porcelain", "--", f]);
    let ledger = ledger(repo)?;
    if !status(&ledger)?.is_empty() {
        return Err(format!(
            "{ledger} has changes that aren't committed. Commit or undo them first, because this is recorded there."
        ));
    }
    let ideas = ws.graph().nodes.iter().filter_map(|n| match &n.data {
        NodeData::Idea(i) if i.became.as_deref() == Some(feature) => Some(n.file.to_string()),
        _ => None,
    });
    let mut files = Vec::new();
    for f in [file.clone()].into_iter().chain(ideas) {
        if !status(&f)?.is_empty() {
            files.push(f);
        }
    }
    if specs.is_empty() && files.is_empty() {
        return Err(format!("everything in {feature} is agreed already"));
    }
    let was = git::sha(repo, "HEAD")?;
    if !files.is_empty() {
        commit(repo, &format!("Agree {feature}: {title}"), &files)?;
    }
    if !specs.is_empty()
        && let Err(e) = record(store, &ledger, &file, &specs)
    {
        // The rows and the text they name belong together.
        if !files.is_empty() {
            let _ = git::text(repo, &["reset", "-q", "--soft", &was]);
            unstage(repo, &files);
        }
        return Err(format!("it can't be recorded, so nothing was agreed: {e}"));
    }
    if let Some((run, mut talk)) = open {
        talk.end(store, &run)?;
    }
    Ok(specs)
}

/// Adds the rows to the ledger in a commit of their own, because they name the commit before it.
fn record(store: &Store, ledger: &str, file: &str, specs: &[String]) -> Result<(), String> {
    let repo = &store.repo;
    let said = ["log", "-1", "--abbrev=7", "--format=%h %cs", "--", file];
    let said = git::text(repo, &said)?;
    let (commit_, day) = said
        .split_once(' ')
        .ok_or(format!("{file} has no commit"))?;
    let before = std::fs::read_to_string(repo.join(ledger)).ok();
    let text = add_rows(
        before.as_deref().unwrap_or(LEDGER),
        &rows(specs, day, commit_),
    );
    put(store, ledger, &text)?;
    let subject = format!("Record {} as agreed", specs.join(", "));
    commit(repo, &subject, &[ledger.to_owned()]).inspect_err(|_| {
        let _ = match &before {
            Some(t) => put(store, ledger, t),
            None => std::fs::remove_file(repo.join(ledger)).map_err(|e| e.to_string()),
        };
    })
}

/// Commits these files and no other, also ones git doesn't know yet.
fn commit(repo: &Path, message: &str, files: &[String]) -> Result<(), String> {
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let add = [&["add", "--"], &files[..]].concat();
    let commit = [&["commit", "-q", "-m", message, "--only", "--"], &files[..]].concat();
    git::text(repo, &add)
        .and_then(|_| git::text(repo, &commit))
        .map(drop)
        .inspect_err(|_| unstage(repo, &files))
}

fn unstage(repo: &Path, files: &[impl AsRef<str>]) {
    let mut args = vec!["reset", "-q", "--"];
    args.extend(files.iter().map(AsRef::as_ref));
    let _ = git::text(repo, &args);
}

/// Drops an idea, or the feature that was made from it and isn't agreed, and keeps the idea with
/// the owner's reason (SHAPE-4).
pub fn drop_it(store: &Store, id: &str, why: &str) -> Result<(), String> {
    let _lock = store.lock()?;
    let repo = &store.repo;
    let why = why.split_whitespace().collect::<Vec<_>>().join(" ");
    if why.is_empty() {
        return Err("say why, so that you know it later".into());
    }
    on_main(store, git::main_branch(repo)?)?;
    let open = talk(store, id);
    let made = open
        .as_ref()
        .and_then(|(_, t)| t.file.clone().filter(|_| t.made));
    let idea = match &open {
        Some((_, t)) => t.idea.clone(),
        None => Some(id.to_owned()),
    };
    let idea = idea.ok_or(format!(
        "{id} didn't begin as an idea, so it can't be dropped"
    ))?;
    if let Some(f) = &made
        && git::text(repo, &["cat-file", "-e", &format!("HEAD:./{f}")]).is_ok()
    {
        return Err(format!("{f} is on main already, so it can't be dropped"));
    }
    if let Some((run, _)) = &open {
        proc::end(&mut store.processes(run));
    }

    let ws = workspace(store)?;
    let file = idea_file(&ws, &idea).ok_or(format!("there is no idea {idea}"))?;
    let before = ws.text(&file).unwrap_or("").to_owned();
    let after = patch::set_key(&before, "became", None)
        .and_then(|t| patch::set_key(&t, "dropped", Some(&patch::quoted(&why))));
    let after = after.filter(|t| {
        let is = Workspace::in_memory(&[(&*file, t)]);
        matches!(is.graph().node(&idea).map(|n| &n.data),
            Some(NodeData::Idea(i)) if i.dropped.as_deref() == Some(&*why))
    });
    let after = after.ok_or(format!(
        "{file} is written in a way that Plumb can't change. Change it by hand."
    ))?;
    put(store, &file, &after)?;
    if let Err(e) = commit(repo, &format!("Drop {idea}"), std::slice::from_ref(&file)) {
        let _ = put(store, &file, &before);
        return Err(format!("it can't be committed, so nothing changed: {e}"));
    }
    if let Some((run, mut talk)) = open {
        if let Some(f) = &made {
            put_away(store, &run, f)?;
            let _ = std::fs::remove_file(repo.join(f));
        }
        talk.end(store, &run)?;
    }
    Ok(())
}

/// Ends a talk and puts the feature back as it was before (SHAPE-5).
pub fn leave(store: &Store, feature: &str) -> Result<(), String> {
    let _lock = store.lock()?;
    let open = talk(store, feature).filter(|(_, t)| !t.made);
    let (run, mut talk) = open.ok_or(format!("{feature} isn't opened again"))?;
    proc::end(&mut store.processes(&run));
    if let Some(f) = &talk.file {
        put_away(store, &run, f)?;
        put(store, f, &talk.was)?;
    }
    talk.end(store, &run)
}

/// Keeps a draft that goes away beside the talk's logs: nothing else has it.
fn put_away(store: &Store, run: &Run, file: &str) -> Result<(), String> {
    let text = read(store, file).unwrap_or_default();
    let p = store.dir(run).join("draft.md");
    std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))
}

impl Talk {
    fn end(&mut self, store: &Store, run: &Run) -> Result<(), String> {
        self.over = true;
        self.save(store, run)?;
        let _ = std::fs::remove_dir_all(store.copy_of(run));
        Ok(())
    }
}
