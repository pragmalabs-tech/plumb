# Plumb architecture and implementation plan

Status: proposed, v0.1, 2026-12-10. This is the engineering plan for the v1 prototype in `docs/v1-scope.md`, over the format in `docs/format-spec.md`. What the product must do lives in `intent/` (Plumb's own intent, in its own format). This file says how it is built. When the two disagree, `intent/` and the two docs above win, and this file is fixed in the same change.

## 1. Goals that shape every choice

1. **Small.** Few dependencies, no async runtime, no regex engine, no bundled web engine (designs render in the system's own web view, DEC-WEBVIEW). Every dependency is listed in §6 with the reason it earns its place.
2. **Fast.** It parses a whole repo in one pass, re-parses one file on change, and keeps the graph in memory. Budgets are in §5 and are tested.
3. **One engine.** The CLI, CI and the app share one parser (`plumb-core`). The app never re-parses text itself.
4. **Reusable UI.** The look (tokens, primitives, rich text, terminal) lives in crates that know nothing about intent, so a later view (Board, Designs) is one file that composes existing pieces.
5. **Self-hosted.** Plumb's own plan is in `intent/` in this repo. From M1 on, `plumb lint .` runs on Plumb itself in CI. §9 describes the loop.

## 2. Naming

- The product, the app and the CLI are **Plumb** / `plumb`. Crates are `plumb-*`. The desktop binary is `plumb-app` (bundled as Plumb.app later): macOS file names ignore case, so a `Plumb` binary would overwrite `plumb` in `target/`.
- The **file format keeps its own name**: the `intent/` folder, `intent.toml`, `<!-- intent: … -->` comments and `intent.json`. A repo's files must make sense without Plumb ("no lock-in"), so the format is not named after the tool.

## 3. Workspace layout

```
Cargo.toml                 workspace, shared deps, release profile
crates/
  plumb-core/              parse · model · link · lint · patch. Pure Rust, no UI, no threads, no I/O except `load`
  plumb-cli/               binary `plumb`: lint, graph, show, status
  plumb-run/               the factory: one copy of the repo, one worker and one `claude` per build or discussion. No UI
  plumb-ui/                design system on GPUI: theme tokens, primitives, rich text, hover card. No intent types
  plumb-term/              terminal widget: PTY + grid on alacritty_terminal, drawn with GPUI. No intent types
  plumb-web/               the system web view (WKWebView) for design previews. No GPUI, no intent types; the only crate allowed `unsafe`
  plumb-app/               the desktop app: project state, views, dock panels, actions
intent/                    Plumb's own intent (goals, features, specs, rules), linted in CI
examples/shopfront/        fixture repo. Its issues are deliberate: never "fix" them
docs/  design/
```

### Dependency direction

```mermaid
flowchart LR
  cli[plumb-cli] --> core[plumb-core]
  cli --> run[plumb-run]
  run --> core
  app[plumb-app] --> core
  app --> run
  app --> ui[plumb-ui]
  app --> term[plumb-term]
  app --> web[plumb-web]
```

- `plumb-core` depends on no other Plumb crate and never on GPUI. CI enforces this: `cargo tree -p plumb-core -e normal | grep -q gpui` fails the build.
- `plumb-ui`, `plumb-term` and `plumb-web` never depend on `plumb-core`. They take plain data (strings, ranges, colours) and callbacks. The app maps domain data to UI data in one place (`plumb-app/src/present.rs`).
- Only `plumb-ui`, `plumb-term` and `plumb-app` touch GPUI, so GPUI's frequent breaking changes stay inside three crates.

### plumb-run

`plumb run` picks a feature, makes the copy and starts a **worker** (`plumb run-worker`, its own process group), then only watches it. The worker starts `claude -p`, reads its event stream and writes `run.json` after each step, so `plumb runs`, `plumb stop` and the app need nothing but that folder. Every step is also kept, one on a line, in `steps.jsonl`.

The app starts a worker too, from a feature's page (`owner.rs` has what both call). The program that runs it is then the app itself: `plumb-app run-worker RUN REPO` does the work and opens no window, because `Plumb.app` has no CLI in it. An app opened from the Finder has only the system's PATH, so when `claude` isn't on it, that worker asks the person's own shell for theirs once.

- **The copy is a clone, not a worktree.** A worktree shares branches and the stash with the owner's checkout, so a careless command in it could move `main`. The clone's remote is removed, so nothing in it can push.
- **Runs are kept in** `~/Library/Application Support/Plumb/runs/` and copies in `~/.plumb/builds/`, because many build tools fail in a path with a space. `PLUMB_STATE_DIR` moves both.
- **The Master looks before a build starts** (MASTER-1). The worker asks it once about every ready feature. Its holds are kept in `holds.json` beside the runs and are laid over the stages by `stage::with_holds`, which can only turn Ready into Decided; its other answers are ignored. When the first feature is held, the worker goes on with the next one, unless the owner named it. A look that is cut off has begun nothing, so the next `plumb run` starts it over. A hold stays until `plumb lift FEATURE` or until the Master lets it go; after a lift the Master isn't asked about the feature again until it's accepted. Each hold keeps which features were done when it was made. Once another is done, the hold no longer counts for what may start, so the Master is asked about it again first, and lets go or gives a new reason (DESK-8).
- **The Validator's desk** is an export of the branch without its history, with the change beside it, so there are no commit messages to read. It can only read, and starts a new session each time.
- **Checks run in the copy, outside Claude Code's sandbox**, as they would when the owner runs them. How to run them is read from `main`, so a branch can't change it.
- **What an agent can't do is set on the command line:** only its own tools are offered (and checked against what Claude Code says it has), only the project's settings are read, commands run in Claude Code's sandbox with no way out, and nothing can ask for permission. Claude Code calls that sandbox a guard against mistakes, not a security boundary.
- **Skills and servers** (`kit.rs`) are the repo's own, read from `main`. A skill that is off is switched off by name with Claude Code's `skillOverrides`, along with any that the branch adds, and only the ones that are on are allowed (`Skill(NAME)`). The skills that come with Claude Code are off too. A server that is on is passed with `--mcp-config`, and `--strict-mcp-config` keeps out every other. What Claude Code says it has is checked against both. MCP servers are started by Claude Code outside its sandbox, which is why each is off until the owner turns it on. The Validator works beside the repo, so its skills are laid out there as they are on `main`, and its servers are started inside `repo/`.
- **A discussion** (`shape.rs`) is a run of its own kind, kept apart from the builds in `talks/ID.N/` beside them, with what was said, asked and changed in `talk.json`. Any number go on beside a build. For each turn the Shaper gets a new copy of `main` with the owner's `intent/` laid over it, so a draft that isn't committed is in it. What it hands back is used only when it names a goal, gives each new or changed spec a `Done when` and a check, says why for each change and brings no new lint error; otherwise it's told what is wrong, three times at most. Only the feature's own file then goes to the owner's checkout. `stage::with_talks` lays the discussions over the stages, so nothing that is discussed, or needs it, is started.
- **The board** (`board.rs`) is for the app's Board view: the stages as columns, with what each card says. It lays the holds and runs over the graph as `plumb show` does, and reads the runs once, so a card's column and its words are from the same moment.
- **Setting up an agent** (`crew.rs`) is for the app's Agents view: every agent as the next run has it, what it does now in the words of `plumb runs`, and one change at a time, read back before it's committed on `main`.
- **What starts by itself and what is paused** (`desk.rs`, DESK-3, DESK-4) is in `desk.json` beside the runs, so the app, the command line and a worker all go by it. `due` says what may start now; only the app asks it, twice a second, so nothing starts while Plumb is closed. A worker looks between two steps whether it must rest, and then marks its run `by_pause`, which is what Resume goes on with. Plumb doesn't have to be open for that.
- **What the owner last saw** (`left.rs`, DESK-5) is in `left.json` beside the runs: one sentence for each feature, without steps or times. What isn't the same as now is what changed. It's written when the window goes behind another and each time the board changes in front of them, so it's right after a crash too.
- **The order of the missions** (`order.rs`) is for the app's Project view. It swaps two missions in the vision, reads the file back before writing it, and commits it on `main`, because that is where the next feature is chosen from. It never looks at a run, so a build goes on.
- **Processes** are found with `ps` and ended with `kill`, because unsafe code is forbidden. Each is remembered with its start time, so a number used again after a restart is never mistaken for ours.
- **Tests** use a script in place of `claude` that plays a recorded session (`crates/plumb-cli/tests/factory.rs`).

## 4. plumb-core

### 4.1 Modules

| Module | Job |
|---|---|
| `text` | `LineIndex` (byte offset → 1-based line and char column), `Pos`, `Span` |
| `ids` | Hand-written matchers for spec IDs, UPPER-KEBAB IDs, journeys, hashtags. No regex crate |
| `config` | `intent.toml` with defaults (§8 of the spec) |
| `md` | Frontmatter split, YAML with positions, block walk over `pulldown-cmark`'s offset iterator, sections, specs and fields, inline links |
| `html` | A small tolerant scanner (tags, attributes, comments, text, with exact positions): header comment, `data-state`/`data-spec`/`data-rule`, `sf-*` tags, hashtags in text |
| `foundation` | statuses, ledger, rules (with source hashes), glossary how words, journeys |
| `file` | `FileModel`: everything one file contributes. `parse_file(path, text, &Config) -> FileModel` is pure |
| `model` | `Node`, `Edge`, `Issue`, `Graph`, all `serde`, with field order fixed for byte-identical JSON |
| `link` | Resolve every `Ref` from every `FileModel` into edges, add `broken-link` |
| `lint` | One function per code (spec §7), plus `ignore` handling. Each is `fn(&Graph, &Facts) -> Vec<Issue>` |
| `workspace` | `Workspace`: the file map, the cached `Graph`, and `update(path, text)` for incremental re-parse |
| `patch` | `replace(span, text)` for edit-by-position, round-trip tested |
| `fixes` | The fix guide (`docs/fix-guide.md`, embedded at build time): per code, the one-line fix and the prompt, with placeholders filled from an issue. Also `rehash` and `next_id` |

### 4.2 Main types

```rust
pub struct Pos  { pub line: u32, pub col: u32 }                  // 1-based, col counts chars
pub struct Span { pub start: u32, pub end: u32,                  // byte offsets, for patches
                  pub line: u32, pub col: u32, pub end_line: u32, pub end_col: u32 }

pub type Id = Arc<str>;                                          // cheap clone, shared across graph

pub enum NodeKind { Goal, Feature, Spec, Rule, Design, Component, Journey, Doc }
pub struct Node {
    pub kind: NodeKind, pub id: Id, pub file: RelPath, pub span: Option<Span>,
    pub title: Option<String>, pub summary: Option<String>,
    pub data: NodeData,                                          // per-kind fields, see model.rs
}
pub enum EdgeKind { Serves, Contains, Clashes, Needs, Follows, Design, Shows, Applies,
                    Uses, Mentions, Links, Source }
pub struct Edge { pub from: Id, pub to: Id, pub kind: EdgeKind, pub file: RelPath, pub at: Option<Pos> }

pub enum Code { Parse, DuplicateId, BrokenLink, Clash, MissingDoneWhen, NeedsDesign, SaysHow,
                OrphanDesign, OrphanWhy, SourceChanged, NoEvidence, UnknownStatus, RetiredLinked }
pub struct Issue { pub code: Code, pub severity: Severity, pub file: RelPath, pub pos: Pos,
                   pub message: String, pub ids: Vec<Id>, pub ignored: bool }

pub struct FileModel {                                           // the unit of incremental re-parse
    pub path: RelPath, pub hash: u64, pub nodes: Vec<Node>, pub refs: Vec<Ref>,
    pub facts: FileFacts,                                        // ledger rows, statuses, how words, journeys, rule sources
    pub blocks: Vec<Block>,                                      // render tree for the Read view
    pub issues: Vec<Issue>,                                      // parse-time issues only
    pub ignores: Vec<(u32, Code)>,                               // `<!-- intent: ignore code -->` lines
}
pub struct Graph {                                               // derived, rebuilt after every update
    pub nodes: Vec<Node>, pub edges: Vec<Edge>, pub issues: Vec<Issue>,
    by_id: HashMap<Id, u32>, out: Vec<Vec<u32>>, inc: Vec<Vec<u32>>,
}
pub struct Workspace { root: PathBuf, config: Config, files: BTreeMap<RelPath, FileModel>, graph: Arc<Graph> }
```

`Block` and `Inline` are the render tree: headings, paragraphs, lists, tables, code, and inline runs with `Inline::Link { target, span, broken }`. The Read view draws only this, which keeps CLAUDE.md's rule that the app never re-parses text.

### 4.3 Data flow

```
text ──parse_file──► FileModel ──(all files)──► link ──► Graph ──► lint ──► Graph.issues
       pure, per file, cacheable     O(nodes + refs), in memory, single-threaded
```

- **Cold open**: read every file under `intent/` and run `parse_file`. `parse_file` is pure and `Send`, so the app can parse in parallel with `std::thread::scope`. The CLI stays single-threaded, because shopfront takes about a millisecond.
- **Change**: `Workspace::update(path, Some(text))` re-parses that one file, skips it when its hash is unchanged, then re-runs `link` and `lint`. Docs outside `intent/` that rules use as sources are watched too, so `source-changed` updates live.
- **Output**: nodes sorted by (file, byte offset), edges by (file, line, col, kind, to), issues by (file, line, col, code). This sort happens once in `Graph::build`, and gives deterministic JSON.

### 4.4 Never panic

- No `unwrap`/`expect`/indexing on user data. `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]` is set in `plumb-core`.
- A test parses every prefix of every fixture file (truncation at every char boundary) and checks that nothing panics.

## 5. Budgets (tested, not hoped for)

| What | Budget | How it is checked |
|---|---|---|
| Incremental update, 500 generated files | < 50 ms | `tests/budget.rs`, release, `#[ignore]` locally, run in CI |
| `plumb lint examples/shopfront` end to end | < 20 ms | CI timing |
| Cold open to first frame (app) | < 300 ms | `PLUMB_TRACE=1` logs, checked by hand each milestone |
| Outside edit → issues updated in UI | < 200 ms | watcher debounce 50 ms + update + frame |
| `plumb` binary, release, stripped | < 5 MB | CI `ls -l` check |
| `Plumb.app`, release, stripped | < 30 MB | CI check from M2 |
| Project with 500 features: cold open to the graph | < 300 ms | test `project_stays_fast`, also in debug |
| Project with 500 features: one move, zoom or step | < 50 ms | test `project_stays_fast`, also in debug |
| Idle CPU with window open | ~0 % | no polling; GPUI redraws only on change |

Release profile: `lto = "fat"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`. Dev profile builds dependencies at `opt-level = 2` so the UI is usable in debug builds.

## 6. Dependencies

Each one is here because writing it ourselves would be bigger or riskier.

| Crate | Where | Why |
|---|---|---|
| `pulldown-cmark` (no default features) | core | CommonMark + GFM tables with byte offsets |
| `saphyr` | core | YAML 1.2 with node positions (`MarkedYaml`), needed for edge positions in frontmatter (`goals: [GROW-ORDERS]` → col 9). `serde_yaml` is archived |
| `sha2` | core | `Source hash` |
| `serde`, `serde_json` | core, cli, run | the model, `--json`, and the record of each run |
| `toml` | core | `intent.toml` |
| `lexopt` | cli | Four subcommands do not need clap. Saves ~0.5 MB and compile time. *Changes CLAUDE.md's "clap"; recorded here* |
| *none*: hand-written HTML scanner | core | Designs only need tags, attributes, comments and text. About 200 lines in `html.rs` replace `html5ever` and its ~10 crates, and give exact columns where html5ever gives only lines |
| *none*: golden file | tests | `tests/snapshots/shopfront-graph.json`, rewritten with `PLUMB_BLESS=1` after review. No snapshot crate needed |
| `gpui-kit` (=0.13.0) | ui, app | GPUI plus gpui-component through one exact pin: the UI toolkit, with dock, tabs, tree and editor. The app turns on `tree-sitter-markdown`: without a highlighter the editor draws no diagnostics. It also turns on the grammars for code blocks in Read (READ-8): Rust, Bash, TOML, YAML, HTML, CSS, JavaScript, TypeScript, Python and Go, with JSON built in. They add about 5 MB (16 → 21.4 MB release binary); add a language only when a repo needs it |
| `alacritty_terminal` | term | PTY and grid. Zed's terminal is GPL: read it for the approach, copy nothing |
| `notify` | app | file watching. The 50 ms debounce is ten lines in `project.rs`, so no debouncer crate |
| `async-channel` | app | watcher thread → UI task. Already in GPUI's tree |
| `lsp-types` (=0.97, as gpui-base) | app | the editor's inlay-hint type, for status after a spec line in Source. Already in GPUI's tree |
| `objc2-web-kit`, `objc2`, `objc2-foundation`, `objc2-app-kit`, `block2` (0.3 / 0.6, as GPUI) | web, macOS only | the system web view for design previews (DEC-WEBVIEW). macOS ships the engine, so this adds bindings, not a browser. Calling Objective-C is `unsafe` in Rust, so these calls live in `plumb-web`, the one crate whose lints allow it |
| `raw-window-handle` (0.6, as GPUI) | web | the app window's native view, to put the web view in. Already in GPUI's tree |

**GPUI pinning (decided in the M1.5 spike, 2026-12-10).** Depend on **`gpui-kit = "=0.13.0"`** and nothing else from the GPUI family. gpui-kit pins the matching GPUI snapshot (`gpui-pre =0.3.16`, published weekly by Longbridge) and re-exports GPUI (`gpui_kit::*`), `platform`, `base` and `component`. It also turns on `runtime_shaders`, so no Xcode Metal compiler is needed.
- GPUI on crates.io (`gpui 0.3.0`) is not what gpui-component builds against. Don't mix the two.
- gpui-pre needs **Rust 1.100** and doesn't declare it. The spike pins `rust-toolchain.toml` to 1.100.1, and the workspace adopts that pin when GPUI arrives in M2.
- Docs lag the code: gpui-kit's own doc example no longer compiles, because opening a window is now async (`detach_and_log_err`). Read the source, not only the docs, when bumping.
- Measured: release binary 16.2 MB with gpui-component and its assets; about 124 ms to the first frame (warm). Both are within budget (§5).
- Bump policy: move the pin on purpose, one minor version at a time, with the gallery and the spike as the check. Never float.

## 7. plumb-ui: the reusable layer

A small design system. It takes plain data and callbacks, so any GPUI app could use it.

| Module | Provides | Used by |
|---|---|---|
| `theme` | `Theme` (a GPUI `Global`) built from `design/README.md`: colours, sizes, fonts. `Theme::dark()` only in v1 | everything |
| `text` | `caption()`, `mono()`, `prose()` text styles; `dotted_link()`, an ID that opens what it names | everything |
| `pill` | `Pill { tone }`, tones `idea/agreed/built/live/neutral/warn`, and `call/busy/rest/good` for whose turn it is; `strong` for the factory's screens; `legend` is a dot with words | status pills, inlays, tree, hover |
| `id_label` | mono ID in the `id` colour | everywhere an ID shows |
| `button` | 24 px button, 4 px radius, 12 px words of normal weight, `Primary/Default/Ghost/Outline/Call`; `Call` is orange words on a dark tag; one sign makes it square (LOOK-2) | hover card, Fix tab, chips, a feature's page |
| `segmented` | `Rendered | Source`, and a design's states and widths | breadcrumb |
| `tab_strip` | 32 px tabs with close and an active underline | main tabs, dock tabs, terminal tabs |
| `row` | list and tree rows: selected, hover, 2 px accent bar, trailing badge | project panel, issues, links tab |
| `rich_text` | runs of text with style and an optional link payload; dotted and wavy underlines; hover and click per run; syntax colours under the runs | Read view, hover card, Links tab |
| `code` | syntax colours for a piece of code, from the tree-sitter highlighter and theme Source uses, cached per text | code blocks in Read |
| `diagram` | a flowchart from plain nodes and edges: layers by longest path, ordered to cross less, loops routed outside | Mermaid in Read |
| `graph` | a box in its kind's colour (`Hue`) with an ID, a state, a name and parts at any zoom; the dashed box for the rest; and the lines between boxes: what holds what, and arrows around the side of a column | Project |
| `panel` | the top of a page beside a view: ID, state, name, file, Source, close | Project, a feature's page |
| `page` | the parts of that page: the box that asks the person, a choice in it, a line that says how something went, and a fact | a feature's page |
| `hover_card` | 300 ms delayed card, the only shadow in the app | Read, Source, Tree |
| `check` | something that is on or off, with a note under it | Agents, a feature's page |
| `select` | a field with one choice out of several; a press says where to open a `menu` with them | Agents |
| `board` | a column with who has it, its cards, which can be chosen, the line over them, and one piece of work as wide as a page | Board, Agents |
| `chip` | removable chip | Fix tab context, terminal context chip |
| `split` | resizable panels with min/max (dock 300 px to half the window) | shell |
| `bars` | 36 px top bar and 24 px status bar layouts | shell |

Rules for this crate:

- **No intent types.** `Pill` takes a tone, not a status. The app maps status names to tones in `present.rs`, falling back to `neutral` for statuses a repo adds itself.
- **Every primitive is in the gallery.** `cargo run -p plumb-ui --example gallery` draws every primitive in every state, next to the token values. This is how the look is reviewed against `design/screens/*.png`, and it catches regressions after a GPUI bump.
- Where gpui-component already has the widget (dock, tree, input/editor), `plumb-ui` wraps it with the theme rather than rewriting it.

## 8. plumb-term and plumb-app

### 8.1 plumb-term

- A `Terminal` entity: PTY plus grid from `alacritty_terminal`, an event loop on a background executor, and a GPUI element that paints cells (batched by style) and the cursor.
- Two hooks are the only way the app touches the terminal, so the widget stays generic:
  - `trait InputFilter { fn on_word(&self, word: &str, terminator: char) -> Option<String>; }`, for `@ID` → `@path:line` when space or Enter follows. The terminal tracks the word being typed; on a replacement it sends one DEL per echoed char, then the replacement, then the key.
  - `trait LinkDetector { fn find(&self, line: &str) -> Vec<Found>; }` (`Found { range, target: String }`, the target opaque to the terminal), for IDs and `path:line` in the visible grid, with ⌘-hover and ⌘-click.
- The shell is `$SHELL -l` in the repo root, with no wrapper.

### 8.2 plumb-app

```
plumb-app/src/
  main.rs  app.rs          actions, keymap (spec "Keyboard" table), window
  project.rs               Entity<Project>: Workspace, watcher, background re-parse, Arc<Graph> snapshot, events
  nav.rs                   Target { file, span }: open, scroll, flash once, history
  context.rs               the current context (spec under the cursor, selected node, selected issue)
  present.rs               intent → plumb-ui mapping (status → tone, issue → underline, node → row)
  shell/                   title_bar, project_panel, tabs, dock, status_bar
  views/                   read.rs, source.rs, issues.rs: each implements MainView
  panels/                  links.rs, intent.rs, selected.rs, fix.rs
  terminal.rs              tabs, context chip, Expand (InputFilter), Links (LinkDetector)
  fix.rs                   Fix with Claude: context chips, branch, command line. The prompt comes from plumb-core `fixes`
```

```rust
pub trait MainView: Render {
    fn title(&self) -> SharedString;
    fn dock_panel(&self, cx: &App) -> Option<AnyView>;   // Links / Intent / Selected / Fix
    fn context(&self, cx: &App) -> Option<Target>;       // feeds the terminal chip and Insert
}
```

A later view (Board, Designs) is one file in `views/` that implements `MainView` and composes `plumb-ui` pieces.

**State rule**: `Project` owns the `Workspace`. A re-parse runs on the background executor and swaps in a new `Arc<Graph>`. Views keep the `Arc` they render from, so they never lock, and redraw on the `GraphChanged` event.

**Fix with Claude**: a new terminal tab (a plain login shell) gets one command line, written in one function, `issues::claude_command`:

```sh
{ git switch -c 'intent/fix-<code>-<id>' 2>/dev/null || git switch 'intent/fix-<code>-<id>'; } && \
claude '<prompt>' --permission-mode dontAsk --append-system-prompt '<edit only intent/, never commit or push>' \
  --allowedTools 'Read,Glob,Grep,Edit(intent/**),Bash(git status:*),Bash(git diff:*),Bash(plumb lint:*),Bash(plumb fix:*),Bash(plumb show:*)' \
  --disallowedTools 'Bash(git commit:*),Bash(git push:*)' \
  --settings '{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"plumb still <code> <file> <ids>"}]}]}}'
```

`dontAsk` refuses any tool call not allowed above instead of asking, so an edit outside `intent/` is refused (FIX-4). The prompt comes before the options because `--allowedTools` takes a list. The Stop hook runs `plumb still` with the issue's code, file and IDs: while lint still reports that issue, it tells Claude so and Claude keeps going, once; then Claude may stop and say why (AGENT-3). `cargo test -p plumb-app -- --ignored claude_cannot` runs a real session that is asked to edit README.md and commit, and checks it did neither (AGENT-4). The tab stays a shell, so the person commits there after reviewing the diff. FIX-5 needs no exit hook: Claude's edits reach the file watcher like any other, and the Fix tab says "This issue is gone" when its code, file and IDs no longer match an issue. Ignore… writes `<!-- intent: ignore <code> -->` above the issue's line with `plumb_core::patch::ignore_above`, which refuses lines in frontmatter. The app itself never pushes or writes outside `intent/`, and commits only an agent's file, when the owner sets that agent up (AGENTS-2), and the vision, when the owner moves a mission (PROJECT-6).

## 9. Self-hosting: Plumb plans and checks itself

This repo is the first one built with Plumb, from spec to release.

1. **The plan is intent.** Every user-visible behaviour in this plan is a spec in `intent/features/*.md`, with a `Done when`. Features serve the goals in `intent/goals/`. Milestone order is expressed with `Needs:` links, so the Tree view (M5) shows Plumb's own build order.
2. **Rules come from the docs.** Each rule in `intent/_foundation/rules.md` has a `Source:` pointing at a section of `docs/format-spec.md`, `docs/v1-scope.md`, `design/README.md` or this file, with a `Source hash`. When someone changes the spec, `plumb lint .` reports `source-changed` on the rules that came from it. The fix is to recheck the rule and update the hash, with Claude doing it from the Issues view (M6).
3. **Lint gates CI.** From M1: `cargo run -p plumb-cli -- lint . --json` must have zero errors. Warnings are allowed while a what is still an idea.
4. **Commits carry `Spec: ID` trailers.** Every commit that makes a spec true ends with `Spec: PARSE-3` (one or more). Until the GitHub Action exists, the person who merges adds the ledger row (`built`, `PR #N`) by hand in the same PR.
5. **Fixes are suggested the same way everywhere.** `docs/fix-guide.md` says how to fix each issue code, safely, for any repo. The engine reads it, so the CLI (`plumb fix`), the app and the prompt Claude gets all agree. Improving a fix means editing that one file.
6. **Dogfood each milestone.** From M2 on, Plumb's own repo is the first folder opened in Plumb. Friction found there becomes a new spec (next free number) or a new issue, not a note in chat.

## 10. Milestone plan

Each step ends green: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `plumb lint .` with no errors.

### M1: plumb-core and the CLI (no UI)

Status: **done** (2026-12-10). 102 tests; one update in a 500-file repo takes 5.4 ms (release); `plumb` is 1.05 MB.

1. `text`: `LineIndex` and spans, with tests for CRLF, tabs and multi-byte characters.
2. `model` and JSON shape, matching spec §6, with fixed key order.
3. `md`: frontmatter split and YAML with positions → goal and feature nodes and `parse` issues.
4. `md`: the block walk → title, summary, sections, specs, fields, retired specs, render blocks.
5. `md` inline: hashtags (spec §3.4 and §11), Markdown links, skipping code.
6. `foundation`: statuses, ledger, rules with source-section hashing, glossary, journeys.
7. `html`: designs and component pages.
8. `link`: refs → edges, reverse adjacency, `broken-link`.
9. `lint`: the other 12 codes, ignore comments, one unit test module per code.
10. CLI: `lint [path] [--json]`, `graph [path] --json`, `show <ID>`, `status <ID>`, with exit codes.
    Then `fixes`: read `docs/fix-guide.md`; `lint` prints the one-line fix under each issue; `plumb fix <file:line>`, `plumb rehash <RULE>`, `plumb next-id <PREFIX>` (intent/features/fix-guide.md).
11. Tests: the shopfront acceptance test (comparison rules in spec §11), the `graph --json` snapshot, the never-panic sweep, the budget test.
12. Run `plumb lint .` on this repo and fix Plumb's own intent until it has no errors.

### M1.5: Plumb over its own intent

Status: **done** (2026-12-10). The GPUI spike is `spikes/gpui-window/` (run it with `cargo run --release` there).

1. Analyse Plumb's own graph for what lint can't see yet: unused rules, `Needs:` cycles, build order across milestones, vague `Done when`.
2. Fix the docs where the analysis found problems (READ-4's check, GUIDE-7 and SELF-4's milestones).
3. Write each format gap as a spec in `intent/features/format.md`. Build the ones that are clear (FORMAT-1: milestones, `needs-later`, `plumb plan`), and leave the policy ones as ideas for the team (FORMAT-2: evidence without PRs, FORMAT-3: unfollowed rules).
4. GPUI spike: pin the source and versions, and open a window with the theme colours (architecture O1).

### M2–M6 (outline; each gets a task list when it starts)

| M | Key work | Main risk and how it is handled |
|---|---|---|
| M2 | Pin GPUI, theme and gallery, shell layout, project panel, watcher, status bar, ⌘O, ⌘P | GPUI churn: pin exact versions, keep GPUI in three crates |
| M3 | `rich_text` over `Block`s, hover card, nav and flash, Source editor with inlays, underlines and Problems, ⌘/ at the same spec, ⌘S | Dotted underline may need custom painting: fall back to a 1 px dashed quad under each run |
| M4 | plumb-term (PTY, grid, input, selection), dock tabs, context chip, Insert, `@ID`, output links | Largest piece. Build it as a standalone example first (`cargo run -p plumb-term --example term`) |
| M5 | Tree layout (goal → feature → spec columns), edges painted from the graph, clash borders, Selected panel | Layout: simple layered columns, no force layout |
| M6 | Issues view grouped by code, Fix panel (prompts from core `fixes`), Send to Claude, Copy, Ignore… | `claude` flags change: check `--help` at M6, keep the command in one function |

## 11. Open decisions

| # | Decision | When |
|---|---|---|
| O1 | ~~GPUI source and pins~~ **Decided:** `gpui-kit =0.13.0`, Rust 1.100.1 (§6) | done in M1.5 |
| O2 | Rendered Markdown: our own `rich_text` over core `Block`s (proposed), or gpui-component's Markdown view if it supports styled, interactive link spans. gpui-component 0.13 also renders HTML, which may later cover the design pages that are out of scope for v1 | M3 start, one-hour spike |
| O3 | ~~Exact `claude` permission flags for Fix with Claude~~ **Decided:** `--permission-mode dontAsk` with allow and deny lists (§8.2) | done in M6 |
| O4 | Fonts: bundle JetBrains Mono and Source Serif 4 (about 1 MB), system UI font for UI text | M2 |
