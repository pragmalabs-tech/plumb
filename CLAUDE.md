# Plumb

A native desktop app (Rust + GPUI, styled like Zed) for managing the **goals**, **features** and **specs** of a product. They live as plain files in the product's own repo, under `intent/`. Plumb is a wrapper: git and GitHub stay the source of truth, and Claude Code runs in Plumb's built-in terminal. No lock-in: delete the app and the files still make sense.

**This repo is the first one built with Plumb.** Its own plan is in `intent/`, in the format it implements, and `plumb lint .` runs on it.

## Read these before writing code

1. `docs/format-spec.md`: the file format and the parser contract. §11 has the clarifications decided while planning. This is the most important document.
2. `docs/v1-scope.md`: milestones, every control and what it does, and what is out of scope.
3. `docs/architecture.md`: crates, types, budgets, dependencies, the reusable UI layer, and the self-hosting loop.
4. `intent/`: what Plumb must do, as goals, features and specs. Find the specs for the milestone you are working on.
5. `design/README.md`, then `design/screens/` (PNG for the look) and `intent/designs/` (HTML of the v1 screens, for exact sizes and colours).
6. `examples/shopfront/`: the fixture repo and `expected-issues.json`.
7. `docs/roadmap.md`: the goals after M14, the phases that reach them, and why in that order. Work that serves none of its goals waits.

## Build order

Milestones M1 to M6 in `docs/v1-scope.md`, one at a time. M1 (core + CLI) has no UI and must be solid first. Everything else is a view over its model.

## Workspace layout

```
crates/
  plumb-core/   parse, model, link, lint, patch. No UI, no GPUI, no threads
  plumb-cli/    binary `plumb`: lint, graph --json, show <ID>, status <ID>
  plumb-ui/     theme + primitives on GPUI. Never depends on plumb-core
  plumb-term/   terminal widget. Never depends on plumb-core
  plumb-app/    the desktop app, joins everything
intent/                Plumb's own intent
examples/shopfront/    fixture (its issues are deliberate; do not "fix" them)
docs/  design/
```

The format keeps its own names (`intent/`, `intent.toml`, `<!-- intent: … -->`). Only the tool is called Plumb. Inside `intent/`, a **goal** is the business idea (`goals/`), a **feature** groups specs (`features/`), and a **spec** is one product spec with a `Done when` (format v0.2; format-spec §11.22).

## Technical choices

See `docs/architecture.md` §6 for every dependency and the reason for it. In short:

- `pulldown-cmark` with `into_offset_iter()`, plus a `LineIndex` (columns count chars).
- Frontmatter split by hand, parsed with `saphyr` (`MarkedYaml` for positions).
- HTML designs: a small hand-written scanner in `html.rs`, not html5ever.
- `sha2`, `serde`/`serde_json`, `toml`, `lexopt` (not clap), `notify`. Snapshots are golden files (`PLUMB_BLESS=1`), not insta.
- No regex crate, no async runtime.
- GPUI: pin the source and exact versions at M2 start (architecture §6 / O1). Until then no crate depends on GPUI.
- Terminal: `alacritty_terminal`. Zed's terminal crates are GPL: read them for the approach and copy nothing.
- macOS first. Linux should compile. Windows isn't needed for v1.

## Rules for plumb-core

- Never panic on user files. Every problem becomes an issue with a position. `unwrap`, `expect` and indexing are denied by clippy in this crate.
- Deterministic output: nodes are sorted by file, then by offset.
- `plumb lint examples/shopfront --json` matches `expected-issues.json` under the comparison rules in format-spec §11.13. That's the M1 acceptance test.
- Incremental: re-parse the changed file, then rebuild links and lint in memory. Budgets are in architecture §5.
- Expose the model as plain Rust structs. The app never re-parses text.

## Rules for the UI

- `plumb-ui` holds the look: tokens from `design/README.md`, primitives, rich text, hover card. It never imports intent types. Map domain data to UI data in `plumb-app/src/present.rs`.
- Every new primitive goes in the gallery example (`cargo run -p plumb-ui --example gallery`).
- Read before you write: Markdown opens **Rendered**, and ⌘/ switches to Source.
- Every button has exactly the result written in `docs/v1-scope.md`. If a control seems missing, add it to the doc and to `intent/` first.
- Native, quiet, dark, like Zed. No web-style cards, shadows (except the hover card) or big radii.
- The terminal is a real shell. The only rewrite is `@ID` expansion.
- **Fix with Claude** runs `claude` in a terminal tab, on a new branch, allowed to edit only `intent/`. The app never commits, pushes, or edits files outside `intent/`.

## Self-hosting loop

- The owner writes the specs; the builder (Claude) builds them. Before starting a piece of work, find its spec in `intent/features/`. If none exists, or the work needs something no spec says, draft the spec (the next free number, with a `Done when`) and wait for the owner to agree it before writing code.
- Review new specs before building them: lint, clashes, a `Done when` that can't be checked, the wrong feature or goal. Give the notes first.
- Build nothing a spec doesn't cover, and report how each `Done when` was proven: a test, a screenshot run, or a hand check the owner must do.
- End each commit message with one trailer line per spec it makes true: `Spec: PARSE-3`.
- When a what is done, add its ledger row in `intent/_foundation/status.md` in the same PR (`built`, `PR #N`).
- When you change a doc section that a rule names in `Source:`, `plumb lint .` reports `source-changed`. Recheck the rule, then update its `Source hash`.
- `plumb lint .` must report no errors before each commit, from the end of M1 on.

## Working style

- Small commits, one milestone at a time. Run `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` before each commit.
- When the format spec is unclear, choose the simplest reading, add it to format-spec §11, and add a test.
- Keep `docs/progress.md` short: what works, what's next, and decisions made.

## Branches and commits

- Never commit on `main`. Start each milestone or piece of work on a branch named for it (`designs-view`, `ideas`), from an up-to-date `main`.
- One commit per spec (or per phase), with its `Spec:` trailer; the ledger row follows in its own commit, because it cites the SHA.
- Commit subjects are plain sentences in the imperative, under about 60 characters, without type prefixes; the body says why.
- Push the branch and open a PR into `main` (no `gh` here: give the compare link, `https://github.com/pragmalabs-tech/plumb/compare/main...<branch>`).
- Merge with a fast-forward or a merge commit, never a squash or rebase: ledger rows cite commit SHAs, and those SHAs must end up on `main`.
- Push, merge or tag only when asked.

## Releasing

- Semver, one version for the workspace (`[workspace.package] version`). Tags are `vX.Y.Z`.
- Add each change under `## Unreleased` in `CHANGELOG.md` in the same commit.
- Cut a release with `scripts/release.sh X.Y.Z` (it commits and tags, never pushes). Pushing the tag publishes the app and CLI. Details: `docs/releasing.md`, or the `release` skill.
