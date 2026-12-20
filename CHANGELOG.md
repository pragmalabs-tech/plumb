# Changelog

Every release of Plumb, newest first. Versions follow [semantic versioning](https://semver.org): while Plumb is 0.x, a minor version is for a change that breaks the intent format, lint codes or the CLI's output; a patch adds features and fixes that break nothing. The format is [Keep a Changelog](https://keepachangelog.com). Write under **Unreleased** as you go; `scripts/release.sh` turns it into the version's section, and the release notes are that section.

## Unreleased

## [0.3.0] - 2026-12-20

### Changed

- The window's red, yellow and green buttons are in the middle of the 36 px top bar again, and no longer cover the project's name (LOOK-2).
- The README's pictures, its clip and the social card show the screens in the first Plumb's sizes (BRAND-3, BRAND-6, BRAND-7).
- A spec can be agreed with `commit SHA` as evidence too, where `intent.toml` doesn't say which evidence counts (SHAPE-4).
- **Intent format v0.3.** A repo has a vision, `intent/vision.md`, with its missions in order, and every goal names the one it serves with `mission:`. An agreed spec must say how it will be checked, with `Checked by:` (CHECKED-1..3; new codes `bad-check` and `no-check`). `plumb plan` counts the built specs that name no check. Run `plumb migrate` on an older repo: it adds a starting vision and changes only files in `intent/` (VISION-1..5). New lint codes: `no-vision`, `unwritten-vision`, `no-mission`, `orphan-mission`.

- **Project, Board, Agents and the top bar have the first Plumb's sizes.** The top bar is 36 px high, every button 24 px with 12 px words of normal weight, the idea field and Agents' choices as high as the buttons, and text 12–13 px. The count of what needs you is orange words on a dark tag, no longer a filled button. "Since you left" has the head of a feature's page (LOOK-2).
- **A feature's page has the first Plumb's sizes.** Its buttons are 24 px high with 12 px words of normal weight, the field for your words is as high as they are, its text is 13 px and its title 16 px, as before the factory's screens. The head of a goal's and the vision's page in Project is the same, and the pictures of the page show it in a discussion too (PAGE-6).
- **The views are Project, Board and Agents** (⌘1 to ⌘3), and a repo opens on Project. Tree, Issues and Designs are no longer views: a feature's page has its issues, its designs and its file. The terminal is hidden until you ask for it, with ⌃`, in the View menu, or with "Open session in terminal" on a feature's page, which goes on with the agent's session by hand. "Show in tree" is now "Show in Project", and "Ask Claude for ideas" is in a goal's right-click menu (DESK-6).

- The README opens with what Plumb is, how to install it and the Project view, and shows how an idea becomes a merged feature, with a clip of it: the idea, its discussion, the agents at work and the feature accepted (BRAND-4, BRAND-6). Its pictures show Project, Board, a feature's page, a discussion and Agents, and `scripts/screenshots.sh` and `scripts/loop.sh` remake them (BRAND-3). The first fails when a picture isn't at 2x or an old one is left, and `scripts/bundle-macos.sh` when a size is missing from the app's icon (BRAND-2). The social card shows Project (BRAND-7).

### Added

- **Agents build what is ready.** `plumb run` starts the Claude Code CLI on the first feature in `plumb next`, in its own copy of the repo, so your checkout never changes. `plumb runs` shows how it goes, `plumb stop` ends it and keeps the branch, and `plumb answer` puts your answer to its question in the spec and lets it go on. It refuses a branch that changes an agreed spec, its check or the ledger; it has a time limit, waits out your plan's usage limit, and goes on after a crash. Set up its model, tools and time in `intent/agents/` (RUN-1..7; new code `bad-agent`).
- **Every spec is checked by someone who didn't build it.** When a build is handed over, each spec's check is run, then a Validator that sees only the specs, the change and the results says whether the checks really prove them. A failure goes back once, then comes to you with both results. `plumb show` gives the stage: Executing, Checking or Accept (VERIFY-1..4).
- **You accept the result, and only then is it merged.** `plumb accept FEATURE` shows each spec with its proof and, on your yes, merges it into `main` on this Mac and records it in the ledger. It never pushes, and refuses when you have changes of your own in the same files. `plumb send-back FEATURE "…"` gives it back to the Builder with your words exactly as typed (ACCEPT-1, ACCEPT-2).
- **The Master holds work that would go wrong.** Before a build starts, `plumb run` asks a Master what Plumb's own rules can't see, such as two features changing the same screen. What it holds shows as Decided with its reason in `plumb next`, and the next ready feature is built instead. `plumb lift FEATURE` lifts a hold. The Master can never start anything that Plumb holds back. Set it up with `job: master` in `intent/agents/` (MASTER-1).
- **The Master looks again at what it holds.** When another feature is done, a hold from before that is put to the Master once more before the next build starts: it lets the feature go, or holds it with a new reason. A hold that you lifted stays lifted (DESK-8).
- **See and set up every agent.** The new Agents view shows each agent with its job, what it does now (as in `plumb runs`), its model, tools and time limit, and what it must never do. A click changes its model, time or tools, gives it one of the repo's skills, or lets it use an MCP server from `.mcp.json`. Each change is one line in `intent/agents/`, committed on `main`, and the next run uses it. Agent files can have `skills` and `servers`, and the skills that come with Claude Code are no longer given to agents (AGENTS-1..4).
- **See where every feature is.** The new Board view has a column for each stage, Idea to Done, with its features and waiting ideas. Each card says what happens now or what it waits for: a build's step and time, the Master's reason, what is in the way, or that it asks you. Cards move by themselves within a second and can't be dragged. `plumb show` gives the stage of a waiting idea too (BOARD-1..3).
- **See the whole project as one graph.** The new Project view (⌘1) shows the vision, its missions in order, their goals and every feature with its stage, in the colour of whose turn it is: yours, the agents', waiting or done. Each kind has its own colour, a feature's box has its first specs with whether each is proven, and lines on the right show what is still waiting for what. Choose a feature to see what it needs and what it unlocks. A goal with many features shows the ones that matter now, and "… more" opens a list to search and filter beside the graph, which makes room for it. Move and zoom it, or walk it with the arrow keys. Move a mission up or down, on its box or in the list that opens with the vision, and the next pick follows; a build that is running goes on. Board's stages are coloured by whose turn it is too (PROJECT-1..6).
- **Project, Board and Agents look like the agreed design.** They use the whole window, without the list of files. Board has a line that says what may be built now and what is on hold, says over each column who has it, and marks in orange every card that waits for you. Agents has the agents on the left and one agent's page beside them, with everything you can change about it, what it may change, and when it stops and asks. A mission's box is only as tall as its words (LOOK-1).
- **One page to read, decide and follow a feature.** Click a card on Board or a feature in Project, or find it with ⌘P, and its page opens beside them: why it exists, its specs with how each is checked, and what it needs and unlocks. While an agent works you see each step and can stop it. When the Builder asks, you take its suggestion or type another answer. In Accept each spec has its result, its proof and the Validator's words; tick what only you can check, look at the change, then accept it or send it back. What failed twice, broke off or is held says why, with the way out beside it. Each button does exactly what its command does (PAGE-1..6).
- **Start a ready feature from its page.** Build does what `plumb run FEATURE` does, also when another feature is first in line. While one is being built or the agents are paused it can't be pressed, and it says why (PAGE-7).
- **Discuss an idea until it is decided.** Click an idea on Board and say what you want. The Shaper writes it as a feature with specs, and asks one question at a time, with choices and the one it recommends; pick one or type your own answer. What it changed since you looked shows before, now and why. Agree commits the feature and records its specs as agreed, Drop keeps the idea with your reason. To change something that was agreed, say so on its page: first you see what depends on it, and what is merged stays until you accept the new version. Set the Shaper up with `job: shaper` in `intent/agents/` (SHAPE-1..5).
- **Put an idea in from any screen.** ⌘N, one line and Enter: it's a file in `intent/ideas/` and a card on Board, before any agent runs. The field is in the top bar, as high as the buttons beside it and with the same border (DESK-1).
- **See what needs you.** The bar over every screen counts the discussions, questions, failed checks and results that wait for you. Press it to open the one that blocks the most (DESK-2).
- **The next feature can start by itself.** Turn on "Start the next one by itself" on Board, for each repo, and while Plumb is open the next ready feature starts as soon as nothing is being built (DESK-3).
- **Pause the agents.** Let them finish their step, or stop them at once. Nothing new starts until you resume, also not by an answer, a result you send back or a discussion, and then each goes on from where it was, also when Plumb was quit in between (DESK-4).
- **Since you left.** When you come back, one page says what finished, what moves and what waits for you, and each line opens its feature (DESK-5).
- **Every issue beside any screen.** The count at the bottom opens the whole list, with each issue's place one click away (DESK-7).
- **A screenshot can prove a spec.** `Checked by: shot NAME` takes a picture of the running app with the command you set under `[checks]`, and the Validator looks at it. An opened design is in the picture too, also in the small frames under it (SHOTS-1, SHOTS-2).
- `plumb check [ID]` runs the checks that specs name and gives each spec its own result and proof. Say how to run a test under `[checks]` in `intent.toml`.
- Ideas live in `intent/ideas/`, one file each, in the words they were said. `plumb plan` lists the ones still waiting; `became:` or `dropped:` says how one ended (INBOX-1, INBOX-2).
- A feature can say which features must be done before it, with `needs:`. Its stage (Idea, Discussion, Decided, Ready or Done) is worked out from its files and shown by `plumb show` and `plumb graph --json`. `plumb next` lists what to build next and why, then what the others wait for (STAGES-1..3; new code `needs-circle`).
- `plumb diff A..B` lists what changed in the intent between two versions in git: specs added, changed and retired, status moves, decisions and notes (STEER-2).

### Fixed

- The fields on a page are darker than the page, as in the design, and Send is a filled button (SHAPE-2).
- The page of a feature that failed twice has a field as wide as the page beside Send back, and says that the Builder has it next; one on hold always says that the Master holds it (PAGE-6).
- The Master's line on Board has its name beside the first line of what it says, not the last (PAGE-6).
- A picture taken with `shot NAME` shows the screen it names even when another window covers Plumb, instead of the first frame the app drew (LOOK-1).
- `plumb migrate` again says when `intent.toml` still names `orphan-why`.
- A spec with several ledger rows takes its status from the last one, not the first, so a spec agreed and then built shows as built (FORMAT-4).

### Not tried yet

- Discussing an idea with the real Shaper. Its tests use a stand-in for `claude`.
- Accepting a feature with the Accept button on its page. Its tests pass, but the first time it was used by hand nothing was merged, and why is not known yet. `plumb accept FEATURE` works.
- Plumb.app isn't notarized, so macOS asks before it opens the first time.

## [0.2.2] - 2026-12-12

### Added

- Text in Read can be selected: drag across paragraphs, lists, tables and code, double-click a word, triple-click a paragraph, Shift-click to extend (READ-12, READ-14).
- ⌘C copies the selection as the text on screen, with list markers and code indentation; ⌘A selects the whole file (READ-13).
- A click on a link still opens it; a drag that starts on a link only selects, and no hover card shows while dragging (READ-15).
- Right-clicking a selection offers Copy, Copy as Markdown (the source lines it covers) and Send to terminal (types `path:first-last`) (READ-16).
- Plumb.app has its own icon in the Dock and Finder, made from Plumb's mark (BRAND-2).
- The dmg opens as one window with Plumb next to an Applications shortcut, and shows Plumb's icon (BRAND-5).
- Clicking an HTML design opens it rendered in a Preview tab, by the system web view, with a bar of its states (each scrolls to its section and lists the specs and rules it proves) and Fit, Desktop, Tablet and Mobile widths. ⌘/ shows its Source. It reloads when the design or the design system changes, reads only `intent/designs/` and reaches no network. On Linux, and on double-click in Designs, designs still open in the browser (PREVIEW-1..8).
- The README opens with the logo, what Plumb is, a screenshot, how goals, features and specs fit, and how to install (BRAND-4).

## [0.2.1] - 2026-12-11

### Added

- Double-clicking an empty part of the title bar does what macOS is set to do (zoom by default, or minimize). A double-click on a view or the Terminal toggle only does what that control does (SHELL-13).
- The Designs view (⌘4): every design in the repo as a card with its states and the specs and rules it links to. Click an ID to open it (DESIGNS-1).
- Designs are grouped by the feature of the specs they show, with a last Not linked group; each group folds, and a design's issues show on its card and open in Issues (DESIGNS-2).
- Each design card shows how far the design has got: the least advanced status among the specs it shows (DESIGNS-3).
- A filter box in the Designs view keeps the designs whose name, short ID, feature, spec or rule matches; Esc clears it (DESIGNS-4).
- Clicking a design's card shows it in the dock's Design tab: its states with their specs and rules, its components and its issues, each of which opens. Double-clicking the card opens the design in the browser (DESIGNS-5).
- A Screens | Components switch in the Designs view lists the component pages, each with its variants and the designs that use it (DESIGNS-6).
- Below the designs, the specs lint says need a design are listed, and **New design** writes `intent/designs/<spec>.html` showing that spec and opens it in Source. It never overwrites a file (DESIGNS-7).
- Each design card shows a picture of the design, made by macOS Quick Look in the background and cached in `~/Library/Caches/Plumb/`, so the view stays usable and the repo is never touched. A design's picture is made again only after it changes (DESIGNS-8).
- Code blocks in Read show their language in a bar above the code and colour the code the way Source does, for Rust, Bash, JSON, TOML, YAML, HTML, CSS, JavaScript, TypeScript, Python, Go and Markdown (READ-8).
- Code blocks have a Copy button, and long lines scroll sideways instead of wrapping (READ-9).
- Mermaid flowcharts in Markdown are drawn as diagrams: boxes, diamonds and circles, labelled and dotted or thick edges, in any direction, with loops routed around the side. Other Mermaid diagrams, and flowcharts with a mistake, show as code under one line saying why, with the line and column of the mistake (READ-10, READ-11).
- Monospace text shows exactly what is written: no ligatures turning `-->` into an arrow.
- `plumb brief GOAL` prints one page about a goal: its metric, now and target, its features with their specs by status, and its open issues (IDEAS-1).
- `plumb brief GOAL --prompt` prints a prompt asking Claude for at most three new specs as ideas toward the goal, with open questions as decisions; the prompt lives in the fix guide and ends with its rules (IDEAS-2).
- **Ask Claude for ideas** on a goal in Tree's Selected tab opens a terminal tab on `intent/ideas-<goal>` and runs `claude` with the goal's prompt, with Fix with Claude's limits: it edits only `intent/` and never commits or pushes (IDEAS-3).
- Dragging a terminal selection above or below the terminal scrolls the history and keeps extending the selection while the pointer is held there, faster the further out it is (TERM-10).
- A program in the terminal that asks for the mouse, such as Claude Code, gets clicks and drags, so it can select and scroll its own history; Shift+drag still selects in Plumb, and ⌘-click still opens links (TERM-11).

### Fixed

- Open in Source on an HTML file in the project panel opened the browser; it now opens the file in Source.

## [0.2.0] - 2026-12-10

### Changed

- **Breaking: format v0.2 uses goals, features and specs.** A goal is the business idea, a spec is the product spec. `intent/why/` is now `intent/goals/`, `intent/what/` is `intent/features/`, and inside them `why:` is `goals:`, `## What` is `## Specs`, a feature's `## Why` is `## Purpose`, `data-what` is `data-spec`, the ledger's `What` column is `Spec`, the commit trailer is `Spec:`, and `orphan-why` is `orphan-goal`. The app and the CLI use the new words. `plumb graph --json` is model version 2 (kinds `goal` and `spec`). Run `plumb migrate` once per repo (format-spec §11.22).
- `says-how` works in a repo whose glossary has no `## How words`, using a built-in starter list (Redis, database, cache, queue, endpoint and others). A repo's own `## How words` replaces it, and an empty one turns it off (format-spec §11.21).

### Added

- `plumb agent-rules` prints the format's rules for coding agents: the steps for building a spec and the rules every fix follows. `--write` keeps them in `intent/CLAUDE.md`, which Claude Code reads when it works there, and never replaces a file it didn't write.
- Fix with Claude no longer passes a `Write(intent/**)` rule, which Claude Code ignores with a warning; `Edit(intent/**)` already covers writing files.
- Fix with Claude adds a Stop hook: while `plumb lint` still reports the issue, Claude is told so and keeps going once before it may stop. The hook is the new `plumb still <CODE> <FILE> <IDS>`.
- `plumb migrate` moves a repo from the v0.1 layout to goals, features and specs, changing only files under `intent/`. A repo still in the old layout gets a single `old-layout` error that says to run it.
- Right-click menus on tabs, project panel files, tree nodes and ID links in Read, with keyboard support (`plumb_ui::Menu`).
- Folders in the project panel fold, and the panel moves with the arrow keys and Enter.
- A Docs section in the project panel lists the repo's docs (`docs = [...]` in `intent.toml`, `docs/` by default). Docs open read-only, with their hashtags as links.
- A rule's `Source:` link opens the doc at the section it names, and a followed link puts its target at the top of the view.
- Decision records: `intent/decisions/*.md` with `## Question`, `## Options` and `## Choice`, `Decided by:` on specs, an `open-decision` warning while no choice is written, and an open/decided pill in Read.
- Plumb reopens a repo as it was left: open tabs, dock width and folded folders. The state is kept outside the repo.
- The terminal has a history scrollbar. The mouse wheel goes to a program that asked for the mouse, as arrows to a full-screen program, and otherwise scrolls the history; ⇧ + wheel always scrolls the history.

### Fixed

- Tree nodes stay on one line and end in "…" instead of being cut off, and Show in tree scrolls the node into view.
- The dock can be dragged from 300 px up to half the window.

## [0.1.1] - 2026-12-10

The first published release: it contains everything listed under 0.1.0 below, which was tagged but never published.

### Fixed

- Releases build on GitHub's `macos-latest` runners; the `macos-14` image is retired, so v0.1.0's tag built no Mac assets and published no release.

## [0.1.0] - 2026-12-10

The first release: everything in v1 scope (M1 to M6).

### Added

- `plumb` CLI: `lint` (with `--json`), `graph --json`, `show`, `status`, `plan`, `fix`, `rehash` and `next-id`, over the intent format in `docs/format-spec.md`.
- Fifteen lint codes, each with a written fix in `docs/fix-guide.md`; levels set per repo under `[lint]` in `intent.toml`.
- Plumb.app (macOS): project panel, Read view with live links, status pills and hover cards; Source view with underlines, status inlays and a Problems list; live re-parse on every save.
- A real shell in the dock, with `@ID` expansion, a context chip, Insert ⌘⇧I, and ⌘-click links in output.
- Tree view: why → feature → what, drawn from the graph, with clashes in orange.
- Issues view: grouped by code, with Fix with Claude (prompt from the fix guide, run on an `intent/fix-…` branch, edits limited to `intent/`), Copy prompt and Ignore….
- CI on every push and pull request, and releases from `vX.Y.Z` tags with the app (dmg, zip) and the CLI for macOS and Linux.
