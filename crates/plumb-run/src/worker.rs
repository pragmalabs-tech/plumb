//! The background process that takes one run as far as it can go without the owner.

use std::time::{Duration, Instant};

use serde_json::Value;

use crate::claude::{Ask, End, News};
use crate::store::{Phase, Question, Run, State, Store, now};
use crate::{agent, git, goalposts, prompt};

/// Works on a run until the owner is needed. Every way out is written in the run's record.
pub fn work(store: &Store, name: &str) -> Result<(), String> {
    let mut run = store.load(name)?;
    if let Err(why) = steps(store, &mut run) {
        run.rest(State::Broke { why }, 0);
    }
    // The branch is kept in the owner's repo however it went, so nothing is lost with the copy.
    if let Err(e) = git::publish(&store.repo, &store.copy(&run.feature), &run.branch()) {
        run.step = format!("The branch isn't in your repo yet: {e}");
    }
    store.save(&run)
}

fn steps(store: &Store, run: &mut Run) -> Result<(), String> {
    while run.state == State::Working {
        match run.phase {
            Phase::Build => build(store, run)?,
            Phase::Accept => run.rest(State::Waiting, 0),
        }
    }
    Ok(())
}

fn build(store: &Store, run: &mut Run) -> Result<(), String> {
    let copy = store.copy(&run.feature);
    let base = git::workspace_at(&copy, &run.base)?;
    let builder = agent::agent(&base, "builder");
    let end = ask(
        store,
        run,
        &builder,
        &copy,
        prompt::builder_answer(),
        |run| prompt::builder(&base, run, &builder),
    )?;
    let Some(answer) = end else {
        return Ok(());
    };
    if answer["outcome"] == "question" {
        let s = |k: &str| answer[k].as_str().unwrap_or("").trim().to_owned();
        let q = Question {
            spec: s("spec"),
            question: s("question"),
            suggestion: s("suggestion"),
        };
        run.rest(State::Asks(q), 0);
        return Ok(());
    }
    let id = &run.feature;
    git::commit_rest(&copy, &format!("Hand over what was left of {id}"))?;
    let moved = goalposts::moved(&base, &git::workspace_at(&copy, "HEAD")?);
    if moved.is_empty() {
        run.phase = Phase::Accept;
        run.step = "Handed over".into();
    } else {
        let why = moved.join("\n  ");
        run.tell.push(format!(
            "Your branch was refused, because it changes what the owner agreed. Put these back as they were:\n\n{why}"
        ));
        run.rest(State::Refused { why }, 0);
    }
    Ok(())
}

/// Asks an agent, through usage limits and broken calls. None means that the run has come to
/// rest, and why is in its state.
pub(crate) fn ask(
    store: &Store,
    run: &mut Run,
    agent: &agent::Agent,
    cwd: &std::path::Path,
    answer: Value,
    prompt: impl Fn(&Run) -> String,
) -> Result<Option<Value>, String> {
    let dir = store.dir(run);
    let mut broke = 0;
    loop {
        let used = run.worked.saturating_sub(run.limit_from);
        let left = agent.seconds.saturating_sub(used);
        if left == 0 {
            run.rest(State::TimeUp, 0);
            return Ok(None);
        }
        let began = Instant::now();
        run.state = State::Working;
        run.since = Some(now());
        run.heard = now();
        store.save(run)?;

        let session = run.session.clone();
        let mut heard = false;
        let text = prompt(run);
        let end = Ask {
            agent,
            cwd,
            prompt: &text,
            answer: answer.clone(),
            resume: session.as_deref(),
            dir: &dir,
            seconds: left,
        }
        .run(&mut |news| {
            match news {
                News::Session(s) => {
                    heard = true;
                    run.session = Some(s);
                }
                News::Step(s) => run.step = s,
            }
            run.heard = now();
            let _ = store.save(run);
        });
        run.rest(State::Working, began.elapsed().as_secs());
        match end {
            End::Answer(v) => {
                run.tell.clear();
                return Ok(Some(v));
            }
            End::TimeUp => {
                run.rest(State::TimeUp, 0);
                return Ok(None);
            }
            End::Limit(at) => {
                // Without a time, look again in a quarter of an hour.
                let until = at.unwrap_or_else(|| now() + 900);
                run.state = State::Paused { until };
                store.save(run)?;
                while now() < until {
                    std::thread::sleep(Duration::from_millis(500));
                }
                run.tell
                    .push("You were paused by the plan's usage limit, which has reset.".into());
            }
            End::Broke(why) => {
                broke += 1;
                if broke == 3 {
                    run.rest(State::Broke { why }, 0);
                    return Ok(None);
                }
                // A session that can't be opened again is left behind; the work is in the copy.
                if !heard {
                    run.session = None;
                }
                run.tell
                    .push(format!("You broke off before you were done ({why})."));
            }
        }
        run.state = State::Working;
    }
}
