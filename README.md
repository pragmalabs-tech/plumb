<h1>
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="design/brand/wordmark-light.svg">
    <img src="design/brand/wordmark.svg" alt="Plumb" width="230" height="64">
  </picture>
</h1>

**Plumb is a native Mac app where you decide what your product does and why, and agents build it and prove it, from plain files in your own repo.**

```bash
# Plumb.app and the plumb command, on a Mac
curl -fsSL https://raw.githubusercontent.com/pragmalabs-tech/plumb/main/scripts/install.sh | sh -s -- --app
# The plumb command alone, on macOS or Linux
curl -fsSL https://raw.githubusercontent.com/pragmalabs-tech/plumb/main/scripts/install.sh | sh
```

Or download [`Plumb-macos.dmg`](https://github.com/pragmalabs-tech/plumb/releases/latest/download/Plumb-macos.dmg) and drag Plumb to Applications.

<img src="docs/screenshots/project.png" alt="Project: a shop's vision, its missions and goals, and each feature with its stage and whose turn it is" width="720">

## From an idea to a merged feature

![An idea is put in, discussed with the Shaper, built and checked by agents, and accepted](docs/screenshots/loop.gif)

| | What you do | What the agents do |
|---|---|---|
| **1. Idea** | Press ⌘N and type one line | Nothing yet. It's a file in `intent/ideas/` and a card on Board |
| **2. Discussion** | Say what you want, pick answers, and agree or drop it | The Shaper writes a feature with specs, and asks one question at a time |
| **3. Waiting** | Nothing, unless one asks you. Build it with `plumb run`, or let the next one start by itself | The Master holds what would clash. The Builder builds in its own copy of the repo. Then each spec's check is run, and a Validator who didn't build it says whether that proves it |
| **4. Accept** | Read the proof, tick what only you can check, and accept it or send it back | Nothing. Your yes merges it into `main` on this Mac and records it in the ledger. Plumb never pushes |

Agents run on the [Claude Code](https://claude.com/claude-code) command line and your own plan. In the clip and the pictures a stand-in gives the agents' answers, so that a script can remake them, and the waiting is cut; the app, the files and the merge are real.

| Board | A feature's page |
|---|---|
| ![Every feature and idea in the column of its stage, Idea to Done](docs/screenshots/board.png) | ![A feature beside Board, with each step of its build](docs/screenshots/page.png) |
| **A discussion** | **Agents** |
| ![The Shaper's question about an idea, with choices and the one it recommends](docs/screenshots/discuss.png) | ![Each agent, what it works on and what it may use](docs/screenshots/agents.png) |

## How it fits together

- A **goal** is a result the business wants, with a number (`intent/goals/`).
- A **feature** groups specs and says which goals it serves (`intent/features/`).
- A **spec** is one thing a user gets, with a **Done when** that says how it is checked.
- The **vision** (`intent/vision.md`) puts its missions in order, and each goal serves one of them.
- Rules, designs (plain HTML), decisions and a status ledger link to them. `plumb lint` checks every link, and the app shows the same answers.

The files make sense without Plumb: delete the app and they are still Markdown and HTML in git. The format is in [`docs/format-spec.md`](docs/format-spec.md); Plumb's own plan is in [`intent/`](intent/), in that format.

## Install

The two commands at the top check every file they download. `--app` puts Plumb.app (Apple silicon and Intel) beside the `plumb` command; without it you get the command alone, for CI and agents:

```bash
plumb lint .
```

Versions, mirrors and what macOS asks when you open a downloaded app are in [`docs/releasing.md`](docs/releasing.md#installing).

## Map

| Path | What it is |
|---|---|
| `CLAUDE.md` | Instructions for Claude Code: layout, rules, the self-hosting loop |
| `PROMPT.md` | The message that starts the next piece of work |
| `docs/format-spec.md` | The intent file format and the parser contract |
| `docs/v1-scope.md` | Milestones M1–M6, every control and its result, what is out of scope |
| `docs/architecture.md` | How it is built: crates, types, budgets, dependencies, reusable UI |
| `docs/progress.md` | What works, what's next |
| `intent/` | Plumb's own goals, features and specs, in the format Plumb reads |
| `design/` | Screens (PNG and HTML), colours and sizes; `design/brand/` holds the logo and icon |
| `docs/screenshots/` | Pictures of the app, remade by `scripts/screenshots.sh`, and the clip, by `scripts/loop.sh` |
| `examples/shopfront/` | Fixture repo with 9 deliberate issues |
| `crates/` | `plumb-core`, `plumb-cli`, `plumb-ui`, `plumb-term`, `plumb-app` |

## Build

```bash
cargo test
cargo run -p plumb-cli -- lint examples/shopfront
cargo run -p plumb-cli -- lint .          # Plumb checks its own intent
```
