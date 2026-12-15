# Roadmap

Where Plumb goes after M14, in what order, and why. Written 2026-12-10. The goals live in `intent/goals/`; this doc says how we reach them. The owner writes the features and specs for each phase, and the builder builds them. The candidates below are names, not specs.

> **Changed 2026-12-15.** [The factory](factory.md) now sets what is built next, in phases F0 to F4 (DEC-FACTORY). Track T has stopped and NATIVE-TERMINAL is retired (DEC-TERMINAL-HIDDEN). Phase 4 (standards) waits until the factory works on Plumb itself. The pause on the Board, Agents and other new screens is lifted for phase F3. Phases 1 to 3 (checks, steering, the ledger) are done as part of the factory. The rest of this page is kept for its reasoning.

## The idea in one paragraph

Software is built from specs. The owner writes and agrees the specs; the builder (a person or Claude) builds them and still reads and writes code. Every spec says how it is proven, and a machine proves it. The owner reviews a change by reading what changed in the specs, and opens the code only where the specs send them. Plumb holds this together: one core model that links goals, features, specs, checks and status into one picture; a terminal where Claude builds and the owner watches and reviews; and, later, standards on top so any team can keep writing specs its own way.

## The core model

Every repo Plumb opens, whatever standard it follows, must give the parser what it needs to link everything: the tree, lint, the ledger, the brief.

| Concept | Answers | Core? | State on 2026-12-10 |
|---|---|---|---|
| Goal | Why the product exists, as a number | core | Done |
| Feature | Why we build this, and which goal it serves | core | Done |
| Spec | What a user gets | core | Done |
| Validation | How we know it is true | core | Missing: `Done when` is prose and nothing runs it |
| Status and evidence | Where it stands, and the proof | core | Partly: no review step, and the evidence is the builder's word |
| Rule | What holds across features | core | Done |
| Decision | Why a choice was made, and by whom | core | Done |
| Design, journey | What it looks like, where the user is | optional | Done |
| Links | Needs, clashes, follows, design, decided | core | Done |

A standard (Phase 4) may change words, required fields, sentence shape, lint rules, templates and folder layout. It never adds a concept the core lacks: that goes into `docs/format-spec.md` first. Which concepts are core is a proposal until the owner agrees it (see Open decisions).

## Goals

| Goal | Measures | Now | Target | When |
|---|---|---|---|---|
| ~~NATIVE-TERMINAL~~ (retired 2026-12-15) | the 27 behaviours in the Track T checklist, each with a check | 6 of 27 | 27 of 27 by 2027-02-28 | Track T, from now |
| STEER-BY-SPECS | specs agreed by the owner before they were built | 0% | 100% from 2027-01-01 | practice from Phase 0, tools in Phase 2 |
| PROVEN-SPECS | built specs whose named check passed (≤ 10% by hand) | 0% | 100% by 2027-03-31 | Phase 1 |
| ANY-STANDARD | standards that map onto the core, each with a fixture repo | 0 | 2 by 2027-07-31 | Phase 4 |
| FEELS-NATIVE | first frame, app size | 255–296 ms, 20.6 MB | < 300 ms, < 30 MB | guardrail |
| FAST-LOOP | minutes from a lint issue to fixed and re-checked | not timed | < 5 min | guardrail |

Guardrails are never made worse by any phase. The first frame has doubled since M2 (124 ms) and sits just under its budget, so Phase 0 deals with it.

## Two tracks

The owner's time for writing specs is the bottleneck, not the building. So the work runs in two tracks that need different kinds of spec:

- **The main phases (0 to 5)** change the format and the loop. Their specs need careful thought, and each phase starts only when the one before has met its exit.
- **Track T, the terminal,** fixes what the owner meets every day while Claude builds. Its specs are short and concrete (a key, a link, a badge), and each is easy to prove. It runs alongside Phases 0 and 1.

## Track T: the terminal (now to 2027-02-28) → NATIVE-TERMINAL

### Why now

In the new way of working, Claude builds in Plumb's terminal while the owner writes the next specs. The terminal is where the work happens, and the owner reviews what Claude did from it. Every gap there sends the owner to another app, and once there, they stop reading the intent in Plumb. The gaps are also small and easy to prove: a unit test on the bytes a key sends, or a screenshot. That makes Track T the first place to practise PROVEN-SPECS.

### What's wrong today (found while writing this)

- **Shift+Enter sends the message.** `plumb-term/src/keys.rs` sends `\r` for Enter whatever modifier is held, so Shift+Enter and Option+Enter both submit in Claude Code. A native terminal sends `ESC CR` (what Claude Code's `/terminal-setup` configures), or `CSI 13;2u` when the program has turned on the kitty keyboard protocol. `alacritty_terminal` 0.26 already tracks that mode; Plumb ignores it.
- **No input method.** The terminal has no GPUI input handler, so composed input fails: Vietnamese Telex, Chinese, Japanese, and dead-key accents.
- **Paths Claude prints aren't links.** Only `path:line` and IDs are; `Update(crates/plumb-app/src/app.rs)`, `git status` lines and bare paths are not.
- **No signal from Claude.** Bell, OSC 9 notifications and the title Claude sets while working are dropped, so a Claude waiting in a background tab is invisible.

### The checklist (the metric)

Each behaviour works as in a native macOS terminal (Ghostty, Terminal.app) and has a check. ✓ works today, ✗ doesn't, ~ partly.

| # | Behaviour | Now |
|---|---|---|
| | **Typing** | |
| T1 | Shift+Enter starts a new line in Claude Code | ✗ |
| T2 | Option+Enter starts a new line | ✗ |
| T3 | The kitty keyboard protocol is honoured when a program turns it on | ✗ |
| T4 | Option works as Meta: ⌥B, ⌥F, ⌥D, ⌥⌫ in the shell and in Claude | ~ |
| T5 | ⌘←, ⌘→ and ⌘⌫ go to line start, line end, and delete the line | ✗ |
| T6 | Input methods and dead keys: Vietnamese, Chinese, Japanese, accents | ✗ |
| T7 | Paste is bracketed, so pasting several lines into Claude doesn't send them | ✓ |
| T8 | Ctrl+V pastes an image into Claude Code | untested |
| | **Seeing** | |
| T9 | Colour, bold, italic, wide characters and emoji draw correctly | ✓ |
| T10 | The tab is named by the program's title | ✓ |
| T11 | OSC 8 links in output open on ⌘-click | ✗ |
| T12 | ⌘F finds text in the scrollback | ✗ |
| T13 | ⌘K clears; ⌘+ and ⌘− change the font size | ✗ |
| | **Opening files to review** | |
| T14 | ⌘-click on `path:line` opens the file at that line | ✓ |
| T15 | ⌘-click on a bare path opens it: Claude's `Update(path)`, `git status`, compiler errors | ✗ |
| T16 | A code file opens read-only in Source; an intent file opens in Read | ✓ |
| T17 | Dropping a file from Finder or the project panel types its quoted path | ✗ |
| T18 | `plumb open FILE[:LINE]` in the shell opens it in the running app | ✗ |
| T19 | A Changes list shows the files changed since the tab started, each opening as a diff | ✗ |
| | **Sessions** | |
| T20 | A tab shows whether Claude is working, waiting for you, or done | ✗ |
| T21 | Claude waiting in a background tab badges the tab and sends a macOS notification | ✗ |
| T22 | The current folder is tracked (OSC 7), so relative paths open from the right place | ✗ |
| T23 | The terminal can fill the main area, not only the dock, and back (⌘⇧↩) | ✗ |
| T24 | Tabs and their folders come back after quitting and reopening | ✗ |
| T25 | Typing and output stay smooth: `cat` of a 10 MB file, no dropped keys | untested |
| T26 | Dragging a selection past the top or bottom edge scrolls the history (TERM-10) | ✗ |
| T27 | Clicks and drags go to a program that asked for the mouse, such as Claude Code; Shift+drag still selects in the terminal (TERM-11) | ✓ |

### Order inside the track

1. **T1 to T6, typing (by 2026-12-31).** They break Claude Code every day. They're the cheapest to fix and to prove (unit tests on key bytes).
2. **T14 to T19, opening files to review (by 2027-01-31).** These serve the owner's review directly: what Claude touched, one click away. T19 is a first look at Phase 2's review, built for code.
3. **T20 to T22, sessions (by 2027-02-15).** These let the owner write specs while Claude builds, and come back only when needed. That is the "you execute, I prepare" loop.
4. **The rest (by 2027-02-28).**

### Ideas beyond the checklist

Not in the metric yet. Each needs the owner's call.

- **A tab knows its spec.** A Claude tab started from Fix, Ideas or a spec is named by that spec, and its Changes list (T19) is grouped under it. A **Review** button opens `plumb diff` (Phase 2) for that branch next to the code diff.
- **One worktree per Claude tab.** Two specs build at once without their branches fighting over one checkout. It needs care: `git worktree` and Plumb's file watcher.
- **Claude's own hooks feed the tab.** When Plumb starts `claude`, it adds Notification and Stop hooks (the way Fix with Claude adds `plumb still`), so T20 and T21 are exact for those tabs, not guessed from the title.

## Phase 0: make the plan true (by 2026-12-20)

Nobody can steer by a plan that is wrong, so this comes before anything new in the main phases.

- Ledger rows for work that exists but is still marked idea: RELEASE-1, RELEASE-2, RELEASE-4 (CI, the release script, the tag check).
- Decide the remaining old ideas: SHELL-7 (cold start), SELF-4, WORDING-2, WORDING-3. Build them, keep them as ideas on purpose, or retire them.
- Find why the first frame went from 124 ms to about 260 ms, and bring it back down so later work has room.
- Start STEER-BY-SPECS by hand: when the owner hands over a spec, its `agreed` row goes in the ledger before the builder starts.
- `docs/v1-scope.md` stops at M6 and lists as out of scope things that are now built. Decide what v1 means, and make the doc say it, or let `plumb plan` replace its milestone table.

Exit: `plumb plan` shows no spec that is built but marked idea, every goal's `now` is measured, and the first frame is back under its budget with room.

## Phase 1: every spec proves itself (by 2027-03-31) → PROVEN-SPECS

This is the base of the approach: without it, reading specs instead of code is trust, not review. It comes before standards because standards map onto the core, and the core is missing validation. Changing the core after standards exist would break every mapping.

Candidate features:
- **Checked by**: each spec names its check: a test, a command, a screenshot comparison, or `hand: who, when`. Lint reports a built spec with no check, and a hand check older than the last release.
- **plumb check**: runs the checks of one spec, one feature, or the whole repo, and reports per spec.
- **Screenshots in CI**: the `shot` harness runs on a macOS runner and compares against blessed images, so visual specs (about 19 of the 139) are proven too.
- **Goals measured, not typed**: a goal can name the command that measures it, so `now` is filled by a run, not by hand.

The 132 existing specs need their checks named. The builder drafts them in batches by feature; the owner agrees each batch. Most specs already have a test that just isn't named.

Exit: PROVEN-SPECS at 100% for Plumb's own built specs, and the owner's spot-check of five pairs finds no check that proves nothing.

## Phase 2: steer by specs (by 2027-04-30) → STEER-BY-SPECS

The owner's two moments: agree before building, review after. The practice starts in Phase 0; this phase gives it tools.

Candidate features:
- **Agreed means the owner agreed**: lint warns when a commit's `Spec:` trailer names a spec with no `agreed` row older than the commit.
- **plumb diff A..B and a What changed view**: new, changed and retired specs, status moves, new decisions and notes, between two refs. This is what the owner reads on a PR, before any code diff.
- **Spec review before building**: the builder's review of new specs (clashes, a Done when that can't be checked, the wrong feature or goal) becomes a command: lint plus a short report.

Exit: every spec built in the phase was agreed first, and the owner reviewed each PR from `plumb diff`.

## Phase 3: CI writes the ledger (by 2027-05-15) → PROVEN-SPECS

Once checks run (Phase 1) and agreement is recorded (Phase 2), the builder no longer needs to write `built` by hand, and shouldn't: the ledger would only be as honest as the builder. It has already drifted once (RELEASE-1, 2 and 4).

Candidate features:
- **Ledger Action**: when a PR merges, CI runs the checks of every spec in its `Spec:` trailers and writes the `built` rows with the PR as evidence. A failed check writes nothing. The rows reach `main` as a bot commit after the merge (decision 3).
- **Ledger drift**: report a spec whose check passes but which isn't built, and a built spec whose check fails.

Exit: every ledger row for a spec built after 2027-05-15 is written by CI and cites a merged PR.

## Phase 4: standards (by 2027-07-31) → ANY-STANDARD

Only now, with a complete core proven on Plumb itself, do we open it to other ways of writing specs. This is the same rule as M1.5: dogfood first, then generalize.

Candidate features:
- **The core contract, written apart**: `docs/format-spec.md` splits into the core model (what every standard must give the parser) and the Plumb standard (one way to write it).
- **standard = "…" in intent.toml**: picks the words, required fields, lint rules, templates and layout.
- **One imported standard**: GitHub Spec Kit or Kiro's requirements, both used with Claude Code and both with acceptance criteria. Their plans, tasks and design documents have no core concept, so they're kept as prose. A fixture repo in that standard lints clean and shows the same tree.
- **Opening a repo**: detect what is there, suggest a standard with its fixes, preview the mapping (what becomes a goal, feature, spec or check, and what is missing), and apply it on a branch, writing only under `intent/`. Imported repos rarely have goals with a number, so "add your first goal" is a suggested fix, not an error.

Exit: two standards, each with a fixture repo, and a repo in the imported standard opens with a correct tree and lint.

## Phase 5: live and infra (from 2027-08)

`live` is earned by a probe against the running product, not typed. Infra is described by specs (region, cost, uptime) and checked against the infra code. Applying infra stays a step a person approves. Its goal is written at the end of Phase 4, when we know what "live" means for repos other than Plumb.

## Order, and why

1. **Truth before features.** A wrong plan is worse than none.
2. **The terminal alongside, from now.** The owner meets it every day, its fixes are small and easy to prove, and it is where PROVEN-SPECS gets its first practice.
3. **Validation before the rest of the main phases.** It is the missing part of the core, and every later phase relies on it.
4. **Review before automation.** The owner's gate decides what `agreed` means; CI then automates the `built` half.
5. **Ourselves before others.** Each phase runs on Plumb's own repo first. Standards come after the core is proven here.
6. **Live last.** It needs the evidence pipeline from Phases 1 and 3.

## How the app keeps following the goals

- Every feature lists the goals it serves (the format requires it). A feature that serves none of the goals above isn't built until the owner adds or changes a goal.
- `orphan-goal` stays visible: a goal with no feature serving it is a warning, on purpose, until its work starts.
- At the end of each phase, and at the end of Track T, every goal's `now` is measured again and this doc is updated: what moved, what didn't, and what we change because of it.
- Paused until Phase 2 is done: the Board and Agent views and any other new screen. New UI comes only from a spec that serves one of these goals. Track T changes the terminal that exists; it adds no view.
- The builder's rules are in CLAUDE.md: build only from agreed specs, report how each Done when was proven, and propose a spec instead of building anything a spec doesn't cover.

## Open decisions (the owner's)

1. ~~**An outward goal.**~~ Decided 2026-12-11: no adoption goal. Plumb is the owner's tool for building, managing and maintaining applications through specs. Success is measured on the owner's own apps, not on other teams. Open: whether a goal should count the owner's apps other than Plumb that are run this way (a draft is in the reply on the PR).
2. ~~**SELF-HOSTED.**~~ Decided 2026-12-11: retired. Its goal (Plumb runs on its own intent) is met. The self-hosting feature now serves PROVEN-SPECS, and Phase 3 (CI writes the ledger) serves PROVEN-SPECS too, since it makes "built" rest on a check instead of the builder's word.
3. ~~**How CI's ledger rows reach main.**~~ Decided 2026-12-11: a bot commit after the merge. CI writes the row only once the spec's check has passed and the PR has merged, so a row is never written before the merge, and it can cite the PR number. The bot needs permission to push ledger rows to `main`.
4. **FAST-LOOP.** It times fixing a lint issue. The loop that matters now is spec agreed → built → proven. Redefine it as that time?
5. **The core concepts.** Is the core column in the table above right: rules and decisions core; designs and journeys optional?
6. **Standards**: built into Plumb, files in the repo that teams share, or both? Spec Kit or Kiro first? What is the "Laura Chen" standard, and where is it written?
7. **v1**: what it means now that 0.2.0 has shipped.
