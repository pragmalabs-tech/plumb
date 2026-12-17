//! The background process that takes one run as far as it can go without the owner.

use std::time::{Duration, Instant};

use plumb_core::model::{Check, NodeData};
use serde_json::Value;

use crate::check::Outcome;
use crate::claude::{Ask, End, News};
use crate::kit::{self, Kit};
use crate::store::{Phase, Question, Run, State, Store, now};
use crate::{agent, check, desk, git, goalposts, master, prompt, shape};

/// Works on a run until the owner is needed. Every way out is written in the run's record.
pub fn work(store: &Store, name: &str) -> Result<(), String> {
    let mut run = store.load(name)?;
    if let Err(why) = steps(store, &mut run) {
        run.rest(State::Broke { why }, 0);
    }
    // The branch is kept in the owner's repo however it went, so nothing is lost with the copy.
    if !matches!(run.phase, Phase::Master | Phase::Shape)
        && let Err(e) = git::publish(&store.repo, &store.copy(&run.feature), &run.branch())
    {
        run.step = format!("The branch isn't in your repo yet: {e}");
    }
    store.save(&run)
}

fn steps(store: &Store, run: &mut Run) -> Result<(), String> {
    while run.state == State::Working {
        // What is proven only has to say so. Everything else is new work for an agent.
        if run.phase != Phase::Accept && desk::rests(store, run)? {
            break;
        }
        match run.phase {
            Phase::Master => master::look(store, run)?,
            Phase::Build => build(store, run)?,
            Phase::Check => check(store, run)?,
            Phase::Accept => run.rest(State::Waiting, 0),
            Phase::Shape => shape::turn(store, run)?,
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
        run.phase = Phase::Check;
        run.limit_from = run.worked;
    } else {
        let why = moved.join("\n  ");
        run.tell.push(format!(
            "Your branch was refused, because it changes what the owner agreed. Put these back as they were:\n\n{why}"
        ));
        run.rest(State::Refused { why }, 0);
    }
    Ok(())
}

/// Runs every check, then asks someone who didn't build it whether they prove anything. A
/// failure goes back to the Builder once, and the second time to the owner (VERIFY-3).
fn check(store: &Store, run: &mut Run) -> Result<(), String> {
    let copy = store.copy(&run.feature);
    let base = git::workspace_at(&copy, &run.base)?;
    let validator = agent::agent(&base, "validator");
    let specs = prompt::specs(&base, &run.feature);
    let checks: Vec<(String, Vec<Check>)> = specs
        .iter()
        .filter_map(|(n, _)| match &n.data {
            NodeData::Spec(s) => Some((n.id.to_string(), s.checks.clone())),
            _ => None,
        })
        .collect();

    let began = Instant::now();
    run.since = Some(now());
    let used = run.worked.saturating_sub(run.limit_from);
    let left = validator.seconds.saturating_sub(used);
    let how = &base.config().checks;
    let pictures = store.dir(run).join("pictures");
    let results = check::run(&copy, how, &pictures, &checks, Some(left), &mut |c| {
        let _ = store.step(run, c.to_owned());
    })?;
    git::clean(&copy)?;
    run.checked = git::sha(&copy, "HEAD")?;
    run.rest(State::Working, began.elapsed().as_secs());
    let Some(mut results) = results else {
        run.rest(State::TimeUp, 0);
        return Ok(());
    };

    let judge: Vec<_> = results
        .iter()
        .filter(|r| r.outcome() == Outcome::Passed)
        .map(|r| r.spec.clone())
        .collect();
    if !judge.is_empty() && !results.iter().any(|r| r.outcome().failed()) {
        let desk = store.copy(&format!(".check-{}", run.feature));
        git::export(&copy, &run.base, &desk)?;
        kit::lay_out(&validator, &copy, &run.base, &desk)?;
        // Where the prompt says they are (SHOTS-2).
        for p in results.iter().flat_map(|r| &r.proofs) {
            if let Some((from, name)) = p.picture.as_ref().and_then(|f| Some((f, f.file_name()?))) {
                let to = desk.join("pictures");
                std::fs::create_dir_all(&to)
                    .and_then(|()| std::fs::copy(from, to.join(name)))
                    .map_err(|e| format!("{}: {e}", from.display()))?;
            }
        }
        let end = ask(
            store,
            run,
            &validator,
            &desk,
            prompt::validator_answer(),
            |_| prompt::validator(&specs, &results, &validator),
        )?;
        let _ = std::fs::remove_dir_all(&desk);
        let Some(answer) = end else {
            return Ok(());
        };
        for r in &mut results {
            let said = answer["specs"].as_array().into_iter().flatten();
            r.judged = said
                .filter(|s| s["id"] == *r.spec)
                .map(|s| {
                    (
                        s["proven"] == true,
                        s["why"].as_str().unwrap_or("").to_owned(),
                    )
                })
                .next_back();
            if r.judged.is_none() && judge.contains(&r.spec) {
                r.judged = Some((false, "The Validator said nothing about it.".into()));
            }
        }
    }

    let failed = results.iter().any(|r| r.outcome().failed());
    let why = prompt::failures(&results);
    run.tries.push(results);
    if !failed {
        run.phase = Phase::Accept;
    } else if run.tries.len() >= 2 {
        run.rest(State::Failed, 0);
    } else {
        run.phase = Phase::Build;
        run.limit_from = run.worked;
        run.tell.push(format!(
            "You handed it over, and someone else checked it. This isn't proven yet:\n\n{why}\nPut it right. If it fails again it goes to the owner."
        ));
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
    let kit = Kit::new(agent, &store.copy_of(run), &run.base, cwd)?;
    // The Builder and the Shaper go on with their session and hear what happened to it. The
    // Validator starts with a clear head each time.
    let goes_on = matches!(&*agent.job, "builder" | "shaper");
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

        let session = run.session.clone().filter(|_| goes_on);
        let mut heard = false;
        let text = prompt(run);
        let end = Ask {
            agent,
            kit: &kit,
            cwd,
            prompt: &text,
            answer: answer.clone(),
            resume: session.as_deref(),
            dir: &dir,
            seconds: left,
            // A check that is cut off would start over, and the Master is soon done.
            rests: &|| goes_on && store.desk().is_ok_and(|d| d.paused),
        }
        .run(&mut |news| {
            match news {
                News::Session(s) => {
                    heard = true;
                    if goes_on {
                        run.session = Some(s);
                    }
                }
                News::Step(s) => {
                    let _ = store.step(run, s);
                    return;
                }
            }
            run.heard = now();
            let _ = store.save(run);
        });
        run.rest(State::Working, began.elapsed().as_secs());
        match end {
            End::Answer(v) => {
                if goes_on {
                    run.tell.clear();
                }
                return Ok(Some(v));
            }
            End::TimeUp => {
                run.rest(State::TimeUp, 0);
                return Ok(None);
            }
            End::Rests => {
                if desk::rests(store, run)? {
                    return Ok(None);
                }
                let why = "The owner paused everything for a moment, and now it goes on.";
                run.tell.push(why.into());
            }
            End::Limit(at) => {
                // Without a time, look again in a quarter of an hour.
                let until = at.unwrap_or_else(|| now() + 900);
                run.state = State::Paused { until };
                store.save(run)?;
                while now() < until {
                    if desk::rests(store, run)? {
                        return Ok(None);
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
                if goes_on {
                    let why = "You were paused by the plan's usage limit, which has reset.";
                    run.tell.push(why.into());
                }
            }
            End::Broke(why) => {
                broke += 1;
                if broke == 3 {
                    run.rest(State::Broke { why }, 0);
                    return Ok(None);
                }
                // A session that can't be opened again is left behind; the work is in the copy.
                if goes_on {
                    if !heard {
                        run.session = None;
                    }
                    let said = format!("You broke off before you were done ({why}).");
                    run.tell.push(said);
                }
            }
        }
        run.state = State::Working;
    }
}
