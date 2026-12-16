# The factory

**Agreed by the owner, 2026-12-15.** What Plumb becomes, the use cases it must serve, and the order to build it in. The screens are in `design/factory/`, from the "Plumb factory redesign" canvas. Its decisions are in `intent/decisions/`, and each phase's specs go to `intent/features/` for the owner to agree before they are built.

## The idea

You put in an idea, discuss it, and wait. Agents turn it into specs, build it and prove it. **You decide what and why; agents decide how.** You are asked at two fixed moments (agree the specs, accept the result) and whenever a "how" would change the what or the why.

The spec is what moves through the factory. Every station reads it, and no station may go around it.

## The stages

A feature is the unit of work. Its stage is **worked out from facts**, never typed, as status is today.

| Stage | The fact behind it | Who moves it on |
|---|---|---|
| Idea | A file in `intent/ideas/`, or a feature with no specs | You, by choosing to discuss it |
| Discussion | A feature file with a spec that isn't `agreed` | You, by agreeing |
| Decided | Every spec is `agreed`, and something it `needs` isn't Done, or the Master holds it | The Master, when nothing is in the way |
| Ready | Every spec is `agreed`, everything it needs is Done, and the Master has cleared it | The Builder, by picking it |
| Executing | A build run is open | The Builder, by handing over |
| Checking | A check run is open | The Validator: pass, or back to Executing |
| Accept | Every `Done when` has a passed check on the branch | You, by accepting or sending back |
| Done | Every spec is `built`, with the merge commit as evidence | Nobody. A change reopens Discussion |

- A feature with specs at different stages shows the earliest stage among its unfinished specs. Specs already built stay built.
- "Needs you" is a flag, not a stage. A feature can be Executing and still wait for your answer.
- Done means merged on `main` on this Mac. Publishing and `live` stay separate.

## Use cases

Each has a screen on the canvas and a check that says when it works.

### Start

| # | Use case | What happens | Works when |
|---|---|---|---|
| U1 | Start a new project | Four questions become the vision, missions, goals and what we won't do | a new folder has a lint-clean `intent/` after four answers, and no agent has run before you agreed it |
| U2 | Start from existing code | Agents read the repo, list what already works as Done, and mark their guesses about why | every guess is marked until you confirm it, and no file outside `intent/` changes |

### Put in and discuss

| # | Use case | What happens | Works when |
|---|---|---|---|
| U3 | Put in an idea | One line is saved in your words; the Scout links it to a goal and finds duplicates | the idea is saved before any agent runs, and survives a restart |
| U4 | An idea fits no mission | You are asked: drop it, or discuss what it changes in the vision | no feature file exists without a goal |
| U5 | Agents suggest work | When a goal is behind and has little work, the Scout suggests ideas | suggestions stay in Idea until you move them |
| U6 | Discuss an idea | The Shaper writes specs, asks with a recommendation, and shows what changed since you last looked | each change shows before, now and why, and lint is clean |
| U7 | Decide | You choose, agree or drop. Your reason is kept | an `agreed` ledger row exists for each spec, dated before any build |

### Run

| # | Use case | What happens | Works when |
|---|---|---|---|
| U8 | Choose what runs | Plumb checks dependencies; the Master then clears or holds, and says why | a feature whose needs aren't Done can't start, even if the Master clears it |
| U9 | Build | The Builder takes the first Ready feature and works in its own copy of the repo | your own checkout never changes during a build |
| U10 | Watch a build | You see the step, the time taken, and can stop it | stopping ends the process and keeps the branch |
| U11 | The Builder has a question | The run stops and asks; your answer goes into the spec first, then the run continues | the answer is in the spec before any more code is written |
| U12 | Check | The Validator proves each `Done when` without seeing the Builder's reasoning | each spec has its own result and proof |
| U13 | Checks fail | Back to the Builder once; after a second failure it comes to you | there is never a third try without you |

### Finish and learn

| # | Use case | What happens | Works when |
|---|---|---|---|
| U14 | Accept | You see the result and proof; accepting merges it and writes the ledger | the `built` row cites the merge commit, and nothing is pushed |
| U15 | Send back | You say what is different from what you wanted | your words reach the Builder and the Coach unchanged |
| U16 | Agents learn | The Coach suggests a skill, linked to the feedback behind it | no skill changes without your approval |
| U17 | Set up an agent | You choose its model, skills and tools; its limits are shown | a tool that is off can't be used in the next run |

### Steer

| # | Use case | What happens | Works when |
|---|---|---|---|
| U18 | Understand the project | One graph from vision to specs; long lists shorten to "… more" | a project with 500 features opens inside the budgets in architecture §5 |
| U19 | Change what comes first | You reorder the missions; the Master follows | the next pick follows the new order, and running work isn't stopped |
| U20 | Change your mind | You see what depends on a feature before reopening it | what is merged keeps working until you accept the new version |
| U21 | Come back after time away | One page: finished, moving, waiting for you, on hold, spent | every line links to its feature |
| U22 | Pause everything | Nothing new starts; running work stops at a safe step | quitting or a crash while paused loses no work |

## How the spec stays in charge

1. **No spec, no build.** The runner refuses a feature with any spec that isn't `agreed`.
2. **No check, no agreement.** A spec can't be agreed until it says how it is proven (`Checked by`).
3. **A question changes the spec, not just the code.** Answers are written to the spec first.
4. **The Builder can't move the goalposts.** A branch that edits agreed specs or their checks is refused.
5. **The Validator reads the spec, not the Builder's reasons.**
6. **Accept shows specs with proof,** not a code diff. The diff is one click away.

## Who decides what may run

Two layers, so a mistake by an agent can't start the wrong work:

- **Plumb's own code** enforces the hard rules: agreed, needs met, no clash, under the run limits, not paused.
- **The Master agent** judges what code can't: two features changing the same screen, or an order that works against the vision. It can only be stricter than Plumb.

The order is fixed and explained on each pick: your order of missions, then what unblocks the most, then age.

## What changes in the files (format v0.3)

| Add | Where |
|---|---|
| Vision, ordered missions, what we won't do | `intent/vision.md` |
| `mission:` on a goal | goal frontmatter, required |
| `needs:` on a feature | feature frontmatter, a list of feature IDs |
| `Checked by:` on a spec | a field: a test, a command, a screenshot, or `hand: who` |
| Ideas | `intent/ideas/*.md`, one each, your words kept as written |
| Agents | `intent/agents/*.md`: job, model, skills, tools, limits |

- The ledger stays, one row per spec. Only Plumb writes it, on `main`, so branches never fight over it.
- Runs, logs and cost are kept outside the repo, next to the app's layout state. What they prove goes in the ledger.
- `plumb migrate` takes a v0.2 repo to v0.3.

## What we keep, change and stop

| Today | Then |
|---|---|
| `plumb-core`: parser, graph, lint, ledger, render | **Keep.** Add the new files and the stage rule |
| `plumb-cli` | **Keep.** Add `next`, `run`, `check` |
| `plumb-ui`: theme, rich text, rows, pills | **Keep.** Add the graph, board column and form controls |
| Read view, Preview, quick open | **Keep**, inside the page that opens from a card |
| New crate `plumb-run` | Starts and watches `claude`, one process per station. No UI and no GPUI |
| Tree view | **Replaced** by Project |
| Issues view | **Removed as a tab.** Lint problems go to the Shaper; only those that need a decision reach you |
| Designs view | Opens from a feature |
| Source, project panel | One click away, for editing by hand |
| Terminal | Hidden by default. Used by "Open session in terminal" |

Rules and decisions this overturns (DEC-FACTORY, DEC-ACCEPT-MERGES, DEC-TERMINAL-HIDDEN):

- `RULE-LOCAL-WRITES` says Plumb never commits. Agents will commit on their own branches, and Accept merges. Pushing stays yours.
- IDEAS says Plumb never starts an agent by itself, and that there is no vision file.
- CLAUDE.md says the owner writes the specs. The owner will agree them; the Shaper writes them.
- The roadmap pauses the board and new screens, and puts the terminal first. `NATIVE-TERMINAL` is retired and `ANY-STANDARD` waits.

## Build order

Each phase works on Plumb's own repo before the next one starts.

| Phase | What | Exit |
|---|---|---|
| F0 | Agree this page. Take one small feature through every stage by hand, with files and prompts only | you accept the result, and we know which steps needed a person |
| F1 | Format v0.3: vision, missions, needs, `Checked by`, stages, migrate | Plumb's repo is migrated and lint-clean, and `plumb next` gives the same answer every time |
| F2 | The runner, from the command line: build, check, limits, stop, resume | one real feature goes from Ready to Accept with no help, and U8, U9, U11 and U13 have tests |
| F3 | The app: Project, Board and the page, then Agents | you run a whole feature without the terminal |
| F4 | Bugs (BUG), then opening an existing project (START); then the Scout, the Coach and learning, and starting a new project | the share of features you accept the first time goes up over ten features |

Measured throughout: **your minutes per accepted feature**, and **the share accepted the first time**.

## Decided

- **Agents run on the Claude Code CLI** (DEC-CLAUDE-CLI). Plumb starts the `claude` installed on this Mac, with the owner's own sign-in, and never calls a model itself. Plumb works offline; agents need internet.

## Open decisions

The suggestion applies until the owner decides otherwise.

1. **How many builds at once?** Suggested: one until F3. More builds mean more for you to review.
2. **Limits.** Suggested: two failed checks, then it comes to you, and a time limit per feature, set after F0. When the plan's usage limit is reached, work pauses and continues after it resets. Money limits show only when Claude Code is signed in with an API key.
3. **Must you always accept?** Suggested: yes until F4. Then small features with no visible change could skip it.
4. **Who is the customer?** This page assumes the owner. Outside customers would need a way in that isn't this app.
