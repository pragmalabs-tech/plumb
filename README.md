<h1>
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="design/brand/wordmark-light.svg">
    <img src="design/brand/wordmark.svg" alt="Plumb" width="230" height="64">
  </picture>
</h1>

**Plumb keeps a product's goals, features and specs as plain files in its own repo, and shows them as one linked, checked picture in a native Mac app with Claude Code in its terminal.**

![Plumb's Read view: a feature with its specs, their status, and the links they make](docs/screenshots/read.png)

## How it fits together

- A **goal** is a result the business wants, with a number (`intent/goals/`).
- A **feature** groups specs and says which goals it serves (`intent/features/`).
- A **spec** is one thing a user gets, with a **Done when** that says how it is checked.
- Rules, designs (plain HTML), decisions and a status ledger link to them. `plumb lint` checks every link, and the app shows the same answers.

The files make sense without Plumb: delete the app and they are still Markdown and HTML in git. The format is in [`docs/format-spec.md`](docs/format-spec.md); Plumb's own plan is in [`intent/`](intent/), in that format.

| Tree | Issues | Designs |
|---|---|---|
| ![Goals, features and specs as a tree](docs/screenshots/tree.png) | ![Every lint issue with Fix with Claude](docs/screenshots/issues.png) | ![Designs grouped by feature](docs/screenshots/designs.png) |

## Install

The app (macOS, Apple silicon and Intel): download `Plumb-macos.dmg` from the [latest release](https://github.com/pragmalabs-tech/plumb/releases/latest), open it and drag Plumb to Applications. Or from the terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/pragmalabs-tech/plumb/main/scripts/install.sh | sh -s -- --app
```

The `plumb` command line alone (macOS and Linux), for CI and agents:

```bash
curl -fsSL https://raw.githubusercontent.com/pragmalabs-tech/plumb/main/scripts/install.sh | sh
plumb lint .
```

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
| `docs/screenshots/` | Pictures of the app, remade by `scripts/screenshots.sh` |
| `examples/shopfront/` | Fixture repo with 9 deliberate issues |
| `crates/` | `plumb-core`, `plumb-cli`, `plumb-ui`, `plumb-term`, `plumb-app` |

## Build

```bash
cargo test
cargo run -p plumb-cli -- lint examples/shopfront
cargo run -p plumb-cli -- lint .          # Plumb checks its own intent
```
