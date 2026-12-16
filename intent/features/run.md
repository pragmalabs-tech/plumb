---
id: RUN
goals: [STEER-BY-SPECS]
journey: fix
milestone: M16
owner: hien
---

# Agents build the next ready feature on their own

One command starts the Builder on the first Ready feature, in its own copy of the repo, and the owner is asked only when a what or a why is missing.

## Purpose

Today the owner starts and watches every Claude session. This is the part that lets them agree the specs, then wait.

## Specs

- **RUN-1** `plumb run` builds the first feature in `plumb next`, or the one named, and refuses one that isn't Ready, saying what it waits for.
  - Done when: with a stand-in for `claude`, `plumb run` starts the first Ready feature; naming a Decided one starts nothing and prints what it waits for; and a second `plumb run` while one is going is refused.
  - Checked by: test run_takes_the_next_ready
  - Decided by: DEC-CLAUDE-CLI
  - Follows: RULE-ONE-ENGINE
  - Needs: STAGES-3
- **RUN-2** Each build has its own branch and its own copy of the repo, so the owner's checkout never changes.
  - Done when: during and after a build that edits and commits files, every file, the branch and the uncommitted changes in the owner's checkout are as they were.
  - Checked by: test owner_checkout_is_untouched
  - Decided by: DEC-ACCEPT-MERGES
  - Needs: RUN-1
- **RUN-3** A branch that changes an agreed spec, its check or the ledger is refused, so the Builder can't move the goalposts.
  - Done when: a build that edits a `Done when`, one that edits a `Checked by:` and one that adds a ledger row are each refused with the line that changed.
  - Checked by: test goalposts_stay
  - Needs: RUN-2
- **RUN-4** `plumb runs` shows each run's feature, step and time taken, and `plumb stop` ends one and keeps its branch.
  - Done when: after `plumb stop` no process of that run is left, the branch has its commits, and `plumb runs` shows it as stopped.
  - Checked by: test stop_keeps_the_branch
  - Needs: RUN-2
- **RUN-5** When the Builder has a question the run stops and asks, and the answer is written in the spec before the build goes on.
  - Done when: a stand-in that asks a question stops the run; `plumb answer` adds the owner's words to the spec on `main` first; and the build goes on from there with the new spec.
  - Checked by: test answer_goes_in_the_spec_first
  - Needs: RUN-3, RUN-4
- **RUN-6** A run ends at its time limit, pauses when the plan's usage limit is reached, and goes on after a crash or restart without losing work.
  - Done when: a run past its limit stops and says so; a usage-limit message pauses it until the time it names; and a run whose process was killed goes on from its last commit.
  - Checked by: test limits_and_restarts
  - Needs: RUN-4
- **RUN-7** An agent's job, model, tools and limits are in a file in `intent/agents/`, and a tool that is off can't be used in the next run.
  - Done when: turning a tool off in the Builder's file leaves it out of what the next `claude` is started with, and an unknown key or tool gives one issue at its line.
  - Checked by: test agent_files_set_the_tools
  - Needs: RUN-1

## Not doing

- More than one build at a time, until F3 (docs/factory.md, open decision 1).
- Pushing. That stays with the owner.

## Notes

The stand-in is a small script that plays a recorded session, so tests use no internet and none of the owner's plan. One real feature is built at the end of F2 to prove the whole line.

RULE-LOCAL-WRITES says Plumb never commits. Building RUN-2 and ACCEPT-1 changes that rule and its section in docs/v1-scope.md, as DEC-ACCEPT-MERGES says.
