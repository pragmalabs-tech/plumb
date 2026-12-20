# Progress

## Works

- **M1 is done: the engine (`plumb-core`) and the `plumb` CLI.**
  - `plumb lint examples/shopfront` gives exactly the 9 expected issues, each with a fix line from `docs/fix-guide.md`.
  - `plumb graph --json` is deterministic and checked against a golden file.
  - Commands: `lint [--json]`, `graph --json`, `show`, `status`, `fix`, `rehash`, `next-id`.
  - 102 tests: every lint code, the acceptance test, the never-panic sweep over every truncation of every fixture file, CLI exit codes.
  - Budgets: one update in a 500-file repo takes 5.4 ms in release (budget 50 ms). `plumb lint` takes under 10 ms. The binary is 1.05 MB (budget 5 MB).
- **Plumb lints itself clean**: 3 goals, 11 features, 81 specs, 14 rules. CI runs the check.
- **The self-improvement loop works.** Editing architecture §6 made Plumb flag RULE-FEW-DEPS; after rechecking the rule, `plumb rehash` cleared it.

- **M1.5 is done.**
  - Plumb's own graph was analysed; the gaps found are written up in `intent/features/format.md`.
  - Milestones are in the format, with `needs-later` and `plumb plan`.
  - GPUI is pinned: `gpui-kit =0.13.0` on Rust 1.100.1. The spike opens Plumb's layout from the `plumb-ui` tokens, first frame in about 124 ms, binary 16.2 MB.

- **M2 and M3 work.** `cargo run -p plumb-app -- examples/shopfront` opens the shell, Read view (links, pills, hover card, Links tab), Source (highlighting, underlines, status inlays, Problems, Intent tab), ⌘P, ⌘/, ⌘S, and live re-parse on outside edits. `plumb_core::render` turns a file into blocks with link spans, so the app never parses text.
- The app binary is `plumb-app`, not `Plumb`: macOS file names ignore case, so `Plumb` overwrote the CLI `plumb` in `target/`. Screens are checked with `cargo run -p plumb-app --features shot` and `PLUMB_STEPS` (see `src/shot.rs`), which saves real frames as PNGs.

- **M4–M6 work.** The dock terminal is a real login shell with `@ID` expansion and ⌘-click links. Tree draws goal → feature → spec from the graph. Issues groups by code; Fix with Claude fills chips and the fix-guide prompt, Send to Claude opens a tab on `intent/fix-<code>-<id>` and runs `claude` limited to `intent/`, Ignore… writes the ignore comment.

- **M9–M12 (on branch `goal-feature-spec`).** Format v0.2: goals, features and specs, with `plumb migrate`. Right-click menus, folding and keyboard in the project panel, a dock up to half the window, the layout kept per repo, a terminal scrollbar and xterm wheel rules. Docs in the panel (read-only), rule Sources opening at their section, Plumb's v1 screens in `intent/designs/`. Decision records with `Decided by:` and `open-decision`. `plumb agent-rules [--write]` and a Stop hook (`plumb still`) for Fix with Claude.

- **M13 (on branch `designs-view`).** Double-click on the title bar zooms (SHELL-13). The Designs view is done (DESIGNS-1..8): cards grouped by feature with status, a filter, the Design tab, a Components switch, New design for specs that need one, and Quick Look pictures cached outside the repo. Read highlights code blocks by language with a Copy bar and sideways scroll (READ-8, READ-9), and draws Mermaid flowcharts natively (READ-10, READ-11).
- **M14 (on branch `designs-view`).** Ideas toward a goal (IDEAS-1..3): `plumb brief GOAL`, `--prompt`, and **Ask Claude for ideas** in Tree. Plumb never starts Claude on its own; a scheduled run belongs outside the app.
- **After M14, on main.** Read selects and copies text (READ-12..16). Plumb has a mark (the P monogram, DEC-LOGO), an app icon, a README front page, a social card, a dmg window, and screenshots remade by `scripts/screenshots.sh` (BRAND-1..5, 7). HTML designs open rendered in a Preview tab on the system web view (PREVIEW-1..8, crate `plumb-web`): states bar, widths, ⌘/ to Source, reload on change, no network.
- **The factory, F0 and F1** (docs/factory.md). Format v0.3: a vision with ordered missions, `mission:` on goals, `needs:` on features, `Checked by:` on specs, ideas in `intent/ideas/`, and stages worked out from the files. `plumb next` says what to build next and why; `plumb diff A..B` lists what changed between two versions; `plumb migrate` adds a starting vision to an older repo.
- **The factory, F2: the runner** (RUN, VERIFY, ACCEPT, MASTER). `plumb run` builds the next ready feature with Claude Code in its own copy of the repo; its checks run and a Validator judges them; `plumb accept` merges it. MASTER was the first feature built this way: 23 minutes, first try, no questions.
- **The factory, F3: Agents** (AGENTS-1..4). Every agent on one screen, with what it does now and what it may use; a click sets it up.
- **The factory, F3: the Board** (BOARD-1..3). Every feature and waiting idea in the column of its stage, with what happens now or what it waits for. Cards move by themselves.
- **The factory, F3: Project** (PROJECT-1..6). One graph from the vision to every feature, with whose turn it is, what a feature needs and unlocks, and the missions in an order that can be changed. It looks like `design/factory/`.
- **The factory, F3: the look** (LOOK-1, LOOK-2). Project, Board and Agents have the parts and places of `design/factory/`, without the list of files, and the first Plumb's sizes: a 36 px top bar, 24 px buttons and fields with 12 px words, text of 12–13 px, and the count of what needs you as orange words on a dark tag. `design/README.md` lists what still differs, and why.
- **The factory, F3: a feature's page** (PAGE-1..7). Beside Board and Project: why a feature exists and its specs, the steps of its build, and buttons to build, answer, accept, send back, stop, go on and lift, each the same as its command.
- **The factory, F3: discussing** (SHAPE-1..5). An idea has a page where the owner talks to the Shaper until it's decided; Agree and Drop end it, and a feature that was agreed can be opened again.
- **The factory, F3: the desk** (DESK-1..8). ⌘N puts an idea in from anywhere. The top bar counts what needs the owner, and pauses the agents without losing work. When it's on, the next ready feature starts by itself. After time away a page says what changed. The views are Project, Board and Agents; the issues and the terminal open beside any of them.
- Screenshot runs draw their own frames (`draw` in `src/shot.rs`): macOS asks a covered or locked window for none, and the picture would be of the first frame, Read with no tabs. `scripts/shot.sh` still waits while the screen is locked.
- **The front page** (BRAND). The README, its five pictures, its clip and the social card show the factory instead of the old views. `scripts/loop.sh` plays one idea from its first line to `main` (`crates/plumb-app/shots/loop.steps`).

## Next

- DESK-6 took the Tree and Designs views away, so the owner can retire what TREE-1..6 and DESIGNS-1..6 and 8 say. New design is in the list of issues now (DESIGNS-7).
- The committed pictures and clip (BRAND-3, 4, 6, 7) were made where no Mac screen or graphics card could be used: the real app and runs, with gpui's shaders done on the processor. Run `scripts/screenshots.sh && scripts/loop.sh && scripts/brand.sh` on a Mac to replace them with frames drawn by Metal.
- Later: 147 built specs name no check yet, and Read draws numbered lists as bullets, which hides the missions' order (for F3).

- Release v0.2.0: the format change breaks v0.1 repos, so the notes must point at `plumb migrate`.

- M7 (release): CI on every push and PR; `scripts/release.sh X.Y.Z` cuts a semver release and pushing the tag publishes Plumb.app and the CLI (docs/releasing.md). Next: the first release (v0.1.0), Developer ID signing and notarization, SHELL-7 cold start, SELF-4 needs lines.

## Not built yet (on purpose)

- Render blocks for the Read view (architecture §4.2). They come with M3, when there is a view to test them against.

## Decisions

- 2026-12-10: Use `lexopt` instead of clap, for size and compile time.
- 2026-12-10: Use `saphyr` for YAML, because it gives node positions.
- 2026-12-10: No GPUI dependency until M2. Pin it then (architecture O1).
- 2026-12-10: Format clarifications are in format-spec §11 (1–18).
- 2026-12-10: Fix suggestions live in `docs/fix-guide.md` and belong to the engine, so the CLI and the app give the same advice in any repo.
- 2026-12-10: Architecture decisions show up in intent as rules sourced from `docs/architecture.md`.
- 2026-12-10: A hand-written HTML scanner replaces html5ever, and golden files replace insta. Both mean fewer dependencies (RULE-FEW-DEPS).
- 2026-12-10: `commit SHA` is evidence for built, so solo work can fill the ledger (FORMAT-2). `unfollowed-rule` is opt-in through `[lint]` in `intent.toml`, which can set any code to error, warning or off (FORMAT-3). Plumb turns it on.
- 2026-12-10: GPUI comes only through `gpui-kit =0.13.0`; it needs Rust 1.100.1 (architecture §6, O1).
- 2026-12-10: Re-parsing runs on the main thread, not a background task with an `Arc<Graph>` swap (architecture §8.2). An update takes ~6 ms, so views read the graph directly and nothing locks. Revisit if a repo breaks the 50 ms budget.
- 2026-12-10: GPUI has no dotted underline, so parsed links use a thin solid underline in the link-underline colour (architecture §10 fallback).
- 2026-12-10: Goal · Feature · Spec, in the UI and the format (DEC-NAMES, `intent/decisions/names.md`). Decisions are recorded there from now on.
- 2026-12-10: `claude` in a trusted folder is a full-screen app (alternate screen, SGR mouse), so its history is its own: the wheel must reach it as mouse reports, which TERM-8 sends. Checked by rendering a recorded session with 60 wheel-ups.
- 2026-12-10: The app's layout state lives in `~/Library/Application Support/Plumb/state.json`, never in the repo (v1-scope "Decided defaults").
- 2026-12-10: App views are `impl Plumb` blocks in `read.rs`, `source.rs`, `tree.rs`, `issues.rs` sharing one state, instead of separate `MainView` entities. Less plumbing for four views; split if a view grows its own state.
- 2026-12-10: Mermaid is drawn natively from a parsed flowchart subset, not a web view or Node: no new dependency, and the app stays small (RULE-FEW-DEPS). Other diagram types show as code.
- 2026-12-10: Monospace text has ligatures off, so code shows exactly what is written.
