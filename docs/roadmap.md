# Roadmap

Where Plumb goes after M14, in what order, and why. Written 2026-12-10. The goals live in `intent/goals/`; this doc says how we reach them. Features and specs for each phase are written by the product owner, then built; the candidates below are names, not specs.

## The idea in one paragraph

Software is built from specs. The owner writes and agrees the specs; the builder (a person or Claude) builds them and still reads and writes code. Every spec says how it is proven, and a machine proves it. The owner reviews a change by reading what changed in the specs, not the code. Plumb holds this together: one core model that links goals, features, specs, checks and status into one picture, and standards on top so any team can keep writing specs its own way.

## The core model

Every repo Plumb opens, whatever standard it follows, must give the parser these six things. They are what lets Plumb link everything: the tree, lint, the ledger, the brief.

| Concept | Answers | State on 2026-12-10 |
|---|---|---|
| Goal | Why the product exists, as a number | Done |
| Feature | Why we build this, and which goal it serves | Done |
| Spec | What a user gets | Done |
| Validation | How we know it is true | Missing: `Done when` is prose, and nothing runs it |
| Status and evidence | Where it stands, and the proof | Partly: no review step, and the evidence is the builder's word |
| Links | Needs, clashes, rules, designs, decisions | Done |

A standard (Phase 4) may change words, required fields, sentence shape, lint rules, templates and folder layout. It never adds a concept the core lacks: that goes into `docs/format-spec.md` first.

## Goals

| Goal | Measures | Now | Target | Phase |
|---|---|---|---|---|
| PROVEN-SPECS | built specs with a check that runs in CI | 0% | 100% by 2027-02-15 | 1 |
| STEER-BY-SPECS | specs agreed by a person before they were built | 0% | 100% from 2027-03-15 | 2 |
| SELF-HOSTED | ledger rows written by CI with a merged PR | 0% | 100% after 2027-04-15 | 3 |
| ANY-STANDARD | standards that map onto the core with nothing lost | 0 | 2 by 2027-06-30 | 4 |
| FEELS-NATIVE | first frame, app size | 255–296 ms, 20.6 MB | < 300 ms, < 30 MB | guardrail |
| FAST-LOOP | minutes from a lint issue to fixed and re-checked | not timed | < 5 min | guardrail |

FEELS-NATIVE and FAST-LOOP are guardrails: no phase may make them worse. The first frame has doubled since M2 (124 ms) and sits just under its budget, so Phase 0 deals with it.

## Phases

### Phase 0: make the plan true (by 2026-12-20)

Nobody can steer by a plan that is wrong, so this comes before anything new.

- Ledger rows for the work that exists but is still marked idea: RELEASE-1, RELEASE-2, RELEASE-4 (CI, the release script, the tag check).
- Decide the remaining old ideas: SHELL-7 (cold start), SELF-4, WORDING-2, WORDING-3. Build, keep as ideas on purpose, or retire.
- Find why the first frame went from 124 ms to about 260 ms, and get it back under 200 ms, so later phases have room.
- `docs/v1-scope.md` stops at M6 and lists as out of scope things that are now built. Decide what v1 means (the first release that meets PROVEN-SPECS is a fair line) and make the doc say it, or let `plumb plan` replace its milestone table.

Done when: `plumb plan` shows no spec that is built but marked idea, every goal's `now` is measured, and the first frame is under 200 ms.

### Phase 1: every spec proves itself (by 2027-02-15) → PROVEN-SPECS

This is the base of the approach: without it, reading specs instead of code is trust, not review. It comes before standards because standards map onto the core, and the core is missing validation. Changing the core after standards exist would break every mapping.

Candidate features:
- **Checked by**: each spec names its check: a test, a command, a screenshot comparison, or `hand: who, when`. Lint reports a built spec with no check.
- **plumb check**: runs the checks of one spec, one feature, or the whole repo, and reports per spec.
- **Screenshots in CI**: the `shot` harness runs on a macOS runner and compares against blessed images, so visual specs (about 19 of the 139) are proven too.
- **Goals measured, not typed**: a goal can name the command that measures it, so `now` is filled by a run, not by hand.

Exit: PROVEN-SPECS at 100% for Plumb's own built specs. The 132 existing specs get their checks attached; most already have a test, it just isn't named.

### Phase 2: steer by specs (by 2027-03-15) → STEER-BY-SPECS

The owner's two moments: agree before building, review after.

Candidate features:
- **Agreed means a person agreed**: an `agreed` ledger row carries who and where (a PR review or a commit by the owner). The builder builds only agreed specs, and lint warns when a commit's `Spec:` trailer names a spec that isn't agreed yet.
- **plumb diff A..B and a What changed view**: new, changed and retired specs, status moves, new decisions and notes, between two refs. This is what the owner reads on a PR instead of the code diff.
- **Spec review before building**: the builder's review of new specs (clashes, Done whens that can't be checked, the wrong feature or goal) becomes a command: lint plus a short report.

Exit: every spec built in the phase was agreed first, and the owner reviewed each PR from `plumb diff`.

### Phase 3: CI writes the ledger (by 2027-04-15) → SELF-HOSTED

Once checks run (Phase 1) and agreement is recorded (Phase 2), the builder no longer needs to write `built` by hand, and shouldn't: the ledger is then only as honest as the builder.

Candidate features:
- **Ledger Action**: when a PR merges, CI runs the checks of every spec in its `Spec:` trailers and writes the `built` rows with the PR as evidence. A failed check writes nothing.
- **Ledger drift**: lint (or the Action) reports a spec whose check passes but which isn't built, and a built spec whose check fails.

Exit: SELF-HOSTED at 100% for specs built after 2027-04-15.

### Phase 4: standards (by 2027-06-30) → ANY-STANDARD

Only now, with a complete core proven on Plumb itself, do we open it to other ways of writing specs. This is the same rule as M1.5: dogfood first, then generalize.

Candidate features:
- **The core contract, written apart**: `docs/format-spec.md` splits into the core model (what every standard must give the parser) and the Plumb standard (one way to write it).
- **standard = "…" in intent.toml**: picks the words, required fields, lint rules, templates and layout.
- **One imported standard**: GitHub Spec Kit or Kiro's requirements, the two most used with Claude Code, both with acceptance criteria. A fixture repo in that standard lints clean and shows the same tree.
- **Opening a repo**: detect what is there, suggest a standard with its fixes, preview the mapping (what becomes a goal, feature, spec or check, and what is missing), and apply it on a branch, writing only under `intent/`.

Exit: two standards, each with a fixture repo, and a repo in the imported standard opens with a correct tree and lint.

### Phase 5: live and infra (from 2027-07)

`live` is earned by a probe against the running product, not typed; infra is described by specs (region, cost, uptime) and checked against the infra code. Applying infra stays a step a person approves. Its goal gets written at the end of Phase 4, when we know what "live" means for repos other than Plumb.

## Order, and why

1. **Truth before features.** A wrong plan is worse than none.
2. **Validation before everything else.** It is the missing part of the core, and every later phase relies on it.
3. **Review before automation.** The person's gate decides what `agreed` means; CI then automates the `built` half.
4. **Ourselves before others.** Each phase runs on Plumb's own repo first. Standards come after the core is proven here.
5. **Live last.** It needs the evidence pipeline from Phases 1 and 3.

## How the app keeps following the goals

- Every feature lists the goals it serves (the format already requires it). A feature that serves none of the goals in the table above isn't built until the owner adds or changes a goal.
- `orphan-goal` stays visible: a goal with no feature serving it is a warning, on purpose, until its phase starts.
- At the end of each phase, every goal's `now` is measured again and this doc is updated: what moved, what didn't, and what we change because of it.
- Paused until Phase 2 is done: the Board and Agent views and any other new screen. New UI comes only from a spec that serves one of these goals.
- The builder's rule (CLAUDE.md): build only from agreed specs, report how each Done when was proven, and propose a spec instead of building anything a spec doesn't cover.

## Open questions for the owner

- Where do standards live: built into Plumb, as a file in the repo that teams can share, or both?
- Which imported standard comes first: Spec Kit or Kiro?
- The "Laura Chen" standard: what is it, and is there a written source?
- What does v1 mean now that 0.2.0 has shipped?
