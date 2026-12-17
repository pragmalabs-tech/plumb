# Plumb v1 prototype: scope and flows

Plumb wraps a git repo (GitHub stays the host) and Claude Code (it runs in the built-in terminal). It does one job: it makes the **goals**, **features** and **specs** of a product easy to read, link, check and fix. It doesn't host code or replace PRs, and it starts agents by itself only when you turn that on (DESK-3).

The first prototype proves this loop: **open a repo → read intent with live links → see problems → fix them with Claude in the terminal → see the problems go away.**

> The prototype is done. What comes next is in [the factory](factory.md), agreed 2026-12-15. This page still describes every control in the app until phase F3 replaces it.

## Milestones, in order

Each milestone ends with something that runs and has tests. Don't start one until the one before it works.

| # | Milestone | Done when |
|---|---|---|
| M1 | `plumb-core` crate and `plumb` CLI | `plumb lint examples/shopfront` prints exactly the 9 issues in `expected-issues.json`, `plumb graph --json` is deterministic, and the tests pass |
| M1.5 | Dogfood the engine | Plumb's own intent lints clean, the gaps found in the format are written up in `intent/features/format.md`, milestones are in the format (`plumb plan` shows them), and GPUI is pinned by a spike that opens a window |
| M2 | App shell | Opening a folder shows the window: project panel, tabs, view switcher, right dock, status bar. Edits made outside the app re-parse within 200 ms |
| M3 | Read view and Source | Markdown renders with link styling and a hover card; ⌘/ flips to Source at the same spec; saving re-parses |
| M4 | Terminal in the right dock | A zsh runs in the repo root, with a context chip, Insert, `@ID` expansion, and IDs in output turned into links |
| M5 | Tree view | goal → feature → spec, with status pills and clash borders; selecting a node shows it in the dock |
| M6 | Issues view and Fix with Claude | Issues are grouped by code; Fix with Claude opens a terminal tab on a new branch and runs `claude` with an editable prompt |

## Out of scope for v1

Board view, the rendered design and component pages, the Agent kit screen, the GitHub Action that writes the ledger, "Fix all", multi-repo, settings UI, themes other than dark. The screens for these are in `design/` so the layout leaves room for them, but nothing for them gets built.

Design links in v1 open the HTML file in the system browser. That's enough to prove the links work. Later, PREVIEW renders a design in a Preview tab with the system web view (DEC-WEBVIEW); the browser stays for Linux.

## Layout (all views)

```
┌ top bar: repo name · Project Board Agents · an idea · Pause agents · 3 need you   ┐
│ project │ tabs                                          │ right dock              │
│ panel   │ breadcrumb · Rendered | Source                │ Links, Issues, Terminal │
│ 240px   │ main view                                     │ min 300px, max ½ window │
├─────────┴───────────────────────────────────────────────┴─────────────────────────┤
│ status bar: branch · ⚠ N issues · goals · features · specs · rules · parsed N ms  │
└───────────────────────────────────────────────────────────────────────────────────┘
```

- **Look**: Zed, not a web page. Dark, quiet chrome, 12–13 px Inter for UI, JetBrains Mono for code and IDs, and a serif (Source Serif 4) only for rendered prose. Colours are in `design/README.md`.
- **Views**: Project · Board · Agents (⌘1 to ⌘3). A repo opens on Project. Read is not a view to choose: it's where a file, its Source or a design opens, from a feature's page, a link, an issue or ⌘P. The list of files is only beside an open file (DESK-6).
- **Right dock**: a tab strip. An open file has its own tab there: Links, or Intent in Source. **Issues** and **Terminal** are there once you ask for them, beside any screen, until you close their tab. The terminal is one session that persists across views; switching or closing tabs or views never kills it.

## Every control and what it does

Each control has a defined result. If you can't say what a button does in one line, don't add it.

### Top bar (DESK-1 to DESK-6)

It's over every screen and looks like the one in `design/factory/`; `design/README.md` lists what differs.

| Control | Result |
|---|---|
| Project, Board, Agents | Opens that view |
| "Put an idea in. One line is enough.", ⌘N | Takes the keys. Enter, or Add idea, writes the line as typed to a new file in `intent/ideas/`, and the idea is on Board. No agent is told, and nothing is committed. An empty line does nothing. Esc goes back to the screen |
| Pause agents | Opens a menu with two ways. From then on nothing new starts, not from a button or `plumb run` either, until you resume |
| Let them finish their step | Pauses. Each agent at work rests when the step it is at ends; a check and the Master finish first |
| Stop them now | Pauses. Each agent at work is stopped at once, and its branch and session are kept |
| Resume agents | Ends the pause, and lets everything that the pause stopped go on from where it was, in the same session |
| 3 need you | How many discussions, questions, failed checks and results wait for you. Click opens the page of the one that the most unfinished features wait for; when that is open already, the next one. It reads "Nothing needs you" at 0 and does nothing then |
| Since you left | Opens the page with what changed while you were away. It's only there when something did |
| Double-click an empty part | Does what macOS is set to do for a title bar double-click: zoom (the default), minimize, or nothing. On a control, only that control's result happens |

### Since you left (DESK-5)

When Plumb comes to the front again, or is opened again, and a feature isn't where you last saw it, a page beside Board or Project says what finished, what moves, what waits for you and what is on hold. A step or a time that went on is no change. It looks like `design/factory/since-you-left.png`.

| Control | Result |
|---|---|
| A line | Opens the page of that feature |
| ✕, Esc | Closes it. "Since you left" in the top bar opens it again, until you were away another time |

### Project panel

| Control | Result |
|---|---|
| Click a file | Opens it in a tab: Markdown in Read, a design under `intent/designs/` in Preview (PREVIEW-1; the system browser on Linux), other HTML in the system browser, anything else in Source |
| ⚠ badge on a file | The issue count for that file. Clicking it opens the list of issues with only that file's |
| `ledger` hint on `status.md` | None; it's a label |
| Click a folder | Folds it (▸, its files hidden) or unfolds it (▾). Opening a file in a folded folder unfolds it |
| ↑ ↓ (panel focused) | Moves the selection one row |
| → / ← (panel focused) | On a folder: unfolds / folds it, or steps into it / to the folder above when it already is. On a file, ← goes to its folder |
| Enter (panel focused) | Opens the selected file, or folds or unfolds the selected folder |
| Docs section | Below the intent, the Markdown files in the docs folders (`docs/`, or the folders `docs` names in `intent.toml`), with the same clicks and keys. A doc opens in Read with its hashtags as links; its Source can't be changed, and ⌘S writes nothing |

### Read view (default for `.md`)

| Control | Result |
|---|---|
| Link (dotted underline) | Every ID, hashtag, field value and file link the parser found. Click opens the target in a tab with the target at the top, and the target flashes once. A rule's `Source:` link opens the doc at the section it names |
| Hover a link for 300 ms | A card with the ID, status pill, `file:line`, the text, and its clashes. Buttons: **Open ↵**, **Show in Project** (its node there, or its feature's; not on what Project doesn't have), **Send to terminal** (types `path:line` at the prompt, never presses Enter) |
| Status pill next to a spec | Read-only, from the ledger. Hover shows the evidence |
| Broken link | Wavy orange underline. Hover shows the issue message, and the card's button is **Fix with Claude** |
| Rendered \| Source, ⌘/ | Switches to Source with the cursor on the same spec. ⌘/ again comes back at the same place |
| Pill on a decision's title | `open` (orange) while it has no `## Choice`, else `decided`; hover shows who decided and when. An open decision is also in the list of issues |
| Links tab in the dock | Outgoing and incoming links for the current file, grouped by kind. Click opens |
| Code block (M13) | A bar above the code with its language on the left and **Copy** on the right, and the code coloured by its language. No label and plain text when the language is missing or unknown. Long lines scroll sideways |
| **Copy** on a code block (M13) | Puts the block's text on the clipboard and shows "Copied" for a second |
| Mermaid flowchart (M13) | Drawn as boxes and arrows in its direction. Any other Mermaid, or one with a mistake, shows as code under one line saying why |
| Drag over text | Selects it, across blocks, in the selection colour. A drag that starts on a link selects and opens nothing; no hover card while dragging. A click clears it (READ-12, READ-15) |
| Double-click, triple-click, Shift-click | Selects a word, a paragraph or list item, or extends the selection (READ-14) |
| ⌘C, ⌘A | ⌘C copies the selection as the text on screen; ⌘A selects the whole file (READ-13) |
| Right-click a selection | **Copy**, **Copy as Markdown** (the source lines it covers), **Send to terminal** (types `path:first-last` at the prompt, never presses Enter) (READ-16) |

### Source view

| Control | Result |
|---|---|
| Editor | Plain text editor with Markdown highlighting. gpui-component's editor is fine |
| Inlay after a spec line | Status and evidence (`● built · PR #318`), read-only |
| Wavy underline | A lint issue at that span. Hover shows the message |
| Save, ⌘S | Writes the file and re-parses. Issues update everywhere |
| Problems panel (bottom) | Issues for this file. Click puts the cursor on the issue |
| Intent tab in the dock | What the parser read for the spec under the cursor, including the JSON |

### Issues (right dock, DESK-7)

| Control | Result |
|---|---|
| ⚠ N issues, in the status bar of every screen | Opens the list of every issue beside the screen you are on, also those that belong to no feature. Pressed again, it closes the list |
| Group header | An issue code and its count. Clicking folds the group |
| Issue row | Click opens the file at the issue: Markdown in Read, a design in Source. The list stays beside it |
| A file's name over the list | The list has only that file's issues. ✕ shows all of them |
| **New design** on a spec that needs one (DESIGNS-7) | Writes `intent/designs/<spec-id>.html` with the design header and one state linked to the spec, then opens it in Source |
| **Fix with Claude** on a row | Shows the fix for that issue in the place of the list |
| ‹ All issues | Goes back to the list |
| Fix: context chips | The files that go with the prompt: the issue's file, the files of linked IDs, and `_foundation/rules.md` when a rule is involved. Each chip can be removed |
| Fix: prompt | An editable textarea pre-filled from a template per issue code (below) |
| **Send to Claude** | Opens a new terminal tab and runs `git switch -c intent/fix-<code>-<id>`, then `claude "<prompt>"`, limited to edits under `intent/` (see CLAUDE.md). The person watches and answers Claude there. When Claude stops, the app re-parses and the issue goes away if it's fixed. Committing is the person's job, in the terminal |
| **Copy prompt** | Copies the prompt with its file list |
| **Ignore…** | Adds `<!-- intent: ignore <code> -->` on the line above the issue, after asking for confirmation. Ignored issues are hidden but still counted in the status bar as "N ignored" |

Prompt template, for a clash:

```
CHECKOUT-5 (one coupon per order) clashes with REFERRAL-2 (credit stacks with one coupon). Both are agreed.
Read the files below. Reply with three ways to resolve it and the one you recommend.
Don't edit anything until I pick one. Then edit only files in intent/, and never code.
Files: @intent/features/checkout.md @intent/features/referral-credit.md @intent/_foundation/rules.md
```

The prompts come from `docs/fix-guide.md`, one section per issue code. The engine reads it, so `plumb fix` prints the same prompt the app shows (see `intent/features/fix-guide.md`).

### Project view (M17, PROJECT-1 to PROJECT-6)

One graph: the vision, its missions in order, their goals, and the features that serve them, each once, under the first goal it serves. What serves nothing hangs at the end. It looks like `design/factory/project.png`, and `design/README.md` lists what differs. Each kind has its own colour and column, a box is as tall as its whole name needs, and what holds others is beside the middle of them. Goals and missions say how many of their features are done. Each feature has its stage, the one `plumb show` gives, in words and in the colour of whose turn it is: yours (Discussion, Accept, and anything that asks you), an agent's (Ready, Executing, Checking), waiting (Idea, Decided) or done. Under its name are its first specs, each "proven" when it's built or the feature is in Accept, else "not yet". With no feature chosen, arrows on the right go from each feature that isn't done to the ones that wait for it. It's read from the same files as Board, as often.

| Control | Result |
|---|---|
| A feature's node | Click, or Enter when it's chosen, opens its page beside the graph and chooses it |
| Another node | Click chooses it, and closes the page. Double-click, or Enter when it's chosen, opens its file in Read |
| A chosen feature | Lines go to each feature it needs, around the left, and from each one that needs it, around the right. No other lines show, and the rest steps back. The bar above names them. A needed feature that is behind "… more" takes the place of one that isn't joined to it |
| Click on the background, Esc | Closes the open page. Esc again, or the same click, chooses nothing, so the lines are again what holds what, and what waits for what |
| … 14 more | Ends a goal with more than 6 features, and says how many are in each stage: the 6 are yours first, then an agent's, waiting and done. Click, or Enter when it's chosen, opens the list of all of them beside the graph. The goal has the white border then, and the graph makes room so that it, its mission and the vision are in view |
| List: search | Keeps the features whose ID, title or stage has the words. Enter opens the page of the chosen one, or of the first |
| List: a stage | Keeps the features in that stage. All shows every stage |
| List: a feature | Click, ↑ or ↓ chooses it in the graph. Double-click or Enter opens its page, and the list is there again when that closes |
| List: Close, Esc | Closes the list |
| ↑ ↓ ← → | Chooses the node above or below, the one it's under, or the first one under it, and brings it into view. An open page goes along to that feature, and closes on anything else |
| Drag, scroll | Moves the graph |
| ⌘ scroll, pinch, − and + (also as keys) | Zooms out or in. When words would be too small to read, only the colours show |
| Fit, 0 | Shows all of it, or as much as fits at the smallest zoom |
| The vision, chosen | Opens its missions in order beside the graph, each with ↑ and ↓. Close or Esc chooses nothing, so it closes |
| ↑ ↓ on a mission or in that list, ⌥↑ ⌥↓ when it's chosen | Moves it one place in `intent/vision.md` and commits that on `main`, so the next pick follows it. Nothing else in the file changes, and a build that is running goes on. When it can't be committed (another branch is checked out, or the file has changes of its own) nothing changes, and the bar above says why. In a folder that isn't a git repo it's only written |

### Board view (M17, BOARD-1 to BOARD-3)

It looks like `design/factory/board.png`, and `design/README.md` lists what differs. A line at the top says what may be built now and what is on hold, and why. Under it is a column for each stage, Idea to Done, with how many it has and who has them, and a line in the colour of whose turn it is. Each feature and each waiting idea is in one of them, the one `plumb show` gives. It's read twice a second from the same files as `plumb show`, and whenever a file in `intent/` changes.

| Control | Result |
|---|---|
| A card | Click opens the page of its feature or idea beside the board, and the card has a white border while it's open |
| What a card says | Read-only: the ID, the title, and what happens now or what it waits for. A build shows its step and time; a held feature the Master's reason; a feature with something in the way what that is. A question, or checks that failed twice, shows as "Asks you". A card that waits for you has an orange border and orange words. It can't be dragged |
| Start the next one by itself, on the Master's line | Turns it on or off for this repo; it's off at first. While it's on and Plumb is open, the first feature in `plumb next` starts when nothing is being built, with nothing pressed. One is built at a time. After work that you stopped, or that broke, it waits for you (DESK-3) |
| … 3 more | Ends a column with more than 5 cards. Click shows them all, and then reads "Show fewer" |

Ready is in the order of `plumb next`, and Done has the newest first. A column scrolls when its cards don't fit, and the board scrolls sideways in a narrow window.

### A feature's page (M17, PAGE-1 to PAGE-7, SHAPE-1 to SHAPE-5)

It opens beside Board or Project, from a card, a node or ⌘P, and stays when you go from one to the other. It looks like the `page-` pictures in `design/factory/`, and `design/README.md` lists what differs. From the top: what needs you, what an agent does or what was found, who has it and what it needs and unlocks, and then its file to read: its purpose, its goal and its specs as written. A spec that names no `Done when` or no check says so. What a run says is read twice a second, from the same files as `plumb runs`. Each button does what the command beside it does, and when that is refused the page says why and nothing changes.

| Control | Result |
|---|---|
| The file's name | Opens the feature's file to read |
| Source, ⌘/ | Opens the feature's file in Source, at the feature |
| An issue | Each issue of its file, or that names it or one of its specs. Click opens its place, as in the list of issues |
| A design | The designs that its specs name, or that show one of them. Click opens it in Preview (the browser on Linux) |
| Open session in terminal | Opens a new terminal tab in the build's copy of the repo and runs `claude --resume` with the agent's session, so you can talk to it yourself. It's there when the run has a session and nobody works in it |
| Close, Esc | Closes the page |
| An ID under Needs first or Unlocks, and a link to a feature in the text | Opens that feature's page. Any other link opens its file in Read |
| Build | `plumb run FEATURE`: starts this feature, also when another one is first in line. It's only there for a feature that is ready. While one is being built or the agents are paused it's off, with the reason beside it. While the Master looks at the feature, its steps show instead |
| Steps | Read-only: what the agent has done, what it does now and what comes next, with the time it has worked out of its limit. The 6 newest done ones show |
| … 12 earlier | Shows every step |
| Stop this work | `plumb stop`: ends the work and keeps its branch |
| An answer to the Builder's question | Click picks it: what the Builder suggests, which is picked at first, or your own words, which also takes the keys to the field. Clicking in the field picks your own words |
| Answer | `plumb answer`, with the answer that is picked. It's off while that one is empty |
| What only you can check | Ticks it, or takes the tick away. A tick counts for this version of the work only |
| Accept | `plumb accept`: merges it into `main` on this Mac and records its specs. It's off until everything that only you can check is ticked. Nothing is pushed |
| A picture that a check took | Click opens it at its full size in the Mac's own viewer |
| See the change | Shows `git diff main...plumb/FEATURE` in the place of the board or the graph. Close brings that back |
| What should be different? and Send back | `plumb send-back`, with your words as typed. It's off while the field is empty. It's there in Accept, and when the checks failed twice |
| Go on | `plumb run FEATURE`: lets work go on that broke off, that you stopped, whose time ran out, or whose branch was refused. The reason is over it |
| Lift | `plumb lift`: lifts the Master's hold. The reason is over it. It starts nothing |
| Discuss or change this, and Send | Sends your words to the Shaper, as typed. It writes or changes the specs in the feature's file, which stays uncommitted until you agree it. The field isn't there while the Shaper works, while it asks something or while the feature is being built. On a feature that was agreed, Send first shows what depends on it, and nothing happens yet (SHAPE-5) |
| Reopen discussion | Sends the words. The feature is in Discussion until you agree it again or leave it, and nothing that needs it is started until then. What is merged stays |
| Leave it as it is, before it's opened again | Closes the box and drops the words |
| An answer to the Shaper's question | Click picks it: one of its choices, where the recommended one is marked and picked at first, or "Something else", your own words. Clicking in the field picks your own words |
| Decide | Sends the answer that is picked to the Shaper, which puts it in the specs. It's off while that answer is empty |
| Changed in this discussion | Read-only: each spec that isn't as you last saw it, with before, now and why. You have seen it once you say something or go away from the page |
| Agree | Commits the feature's file on `main`, with the idea it came from, and then one `agreed` row for each spec that is new or changed. It's off while lint has an error in the feature, and the errors are over it. Nothing is pushed |
| Drop it | Asks for your reason. With one, it writes `dropped:` in the idea's file, commits that on `main`, takes the draft away and closes the page. It's only there for what began as an idea and isn't agreed |
| Keep it | Goes back without dropping anything |
| Leave it as it was, in a discussion | Puts the file of a feature that was opened again back as it was, and ends the discussion |

An idea has a page too, until it has become a feature: its words, and the same field and Drop it. When the Shaper has written the feature, the page is the feature's. While the Shaper works its steps show, with Stop this work; when it broke off, was stopped or ran out of time, Go on lets it go on.

### Agents view (M17, AGENTS-1 to AGENTS-4)

The agents are on the left, and the page of the one that is chosen beside them. It looks like `design/factory/agents-builder.png`, and `design/README.md` lists what differs. What it shows is what the next run would be given, so it's read from `main`. What each agent does now is read every second, from the same files as `plumb runs`.

| Control | Result |
|---|---|
| Agent | One for each job, with or without a file. It says which features the agent has, or "Free"; for the Master, how many can run and how many are on hold. Click opens its page |
| Working on | Read-only: the features in this agent's hands, each with the line `plumb runs` gives |
| What may run | Only on the Master's page, read-only: what can run, and what is on hold with the reason its card on Board has |
| May change, Must never, Stops and asks when | Read-only: how Plumb runs this agent, whatever its file says |
| Time limit, Model | Opens a menu. A choice writes it in the agent's file in `intent/agents/` and commits that on `main`. The one already picked does nothing |
| A skill, an MCP server or one of Claude's own tools | Turns it on or off in the agent's file, and commits that on `main`. Skills are the ones in `.claude/skills/`, servers the ones in `.mcp.json`; both start off |

Each click changes one line. An agent without a file gets one. When it can't be committed (another branch is checked out, or the file has changes of its own) nothing changes, and the page says why.

### Terminal (right dock)

| Control | Result |
|---|---|
| ⌃`, or Terminal in the View menu | Shows the dock with the Terminal tab focused, from anywhere. Pressed again, it returns focus to where it was. Until then there is no terminal on the screen |
| ✕ on the dock's tab | Takes the terminal off the screen. Its shells run on |
| Shell | The user's `$SHELL` in the repo root, with no wrapper and no changed prompt |
| Context chip | Shows the current context: the spec under the cursor in Read or Source, or the issue that is being fixed |
| **Insert ⌘⇧I** | Types the context as `path:line` at the cursor. Never presses Enter |
| `@ID` while typing | When `@` + a known ID is followed by space or Enter, the app replaces it with `@path:line` before forwarding the key. The app owns the keystrokes it sends to the PTY, so this works in any program, `claude` included |
| IDs and `path:line` in output | Detected in the visible grid. ⌘-hover underlines them, ⌘-click opens them. Same behaviour as Zed's terminal links |
| `+` | A new terminal tab. Fix with Claude also creates tabs |
| Mouse wheel | Scrolls the history. In a program that asked for the mouse, the program gets the wheel instead; in a full-screen program that didn't (`less`), it gets ↑/↓. ⇧ + wheel always scrolls the history |
| Scrollbar | A thin thumb on the right edge when there is history above. Dragging it scrolls through the history; typing returns to the prompt |

### Right-click menus

One look everywhere (`plumb_ui::Menu`): placed at the click and kept inside the window. ↑/↓ move the highlight and wrap, Enter picks it, Esc or a click outside closes the menu.

| Target | Item | Result |
|---|---|---|
| Tab | Close | Closes that tab |
| Tab | Close others | Closes every tab but that one |
| Tab | Close to the right | Closes the tabs after that one |
| Tab | Copy path | Puts the repo-relative path on the clipboard |
| Tab | Reveal in project panel | Unfolds the folders holding the file, selects it in the panel and focuses the panel |
| Project panel file | Open | Same as a click |
| Project panel file | Open in Source | Opens the file and shows Source |
| Project panel file | Copy path | Puts the repo-relative path on the clipboard |
| Project panel file | Send to terminal | Types the path at the prompt. Never presses Enter |
| Project panel file | Reveal in Finder | Shows the file selected in Finder |
| Node in Project, or ID link in Read | Open | Opens the file at that ID in Read |
| Node in Project, or ID link in Read | Show in Project | Chooses its node in Project, or its feature's, and brings it into view. A feature's page opens too. Not there for what Project doesn't have |
| Goal, in Project or as a link | Ask Claude for ideas | Opens a terminal tab on the branch `intent/ideas-<goal>` and runs `claude` with the goal's brief, asking for at most three new specs as ideas. Claude may edit only `intent/` and never commits or pushes (IDEAS-3) |
| Node in Project, or ID link in Read | Copy ID | Puts the ID on the clipboard |
| Node in Project, or ID link in Read | Send to terminal | Types `path:line` at the prompt. Never presses Enter |

## Keyboard

| Key | Action |
|---|---|
| ⌘O | Open repo folder |
| ⌘P | Quick open by file name or ID (`CHECKOUT-5` jumps to the spec, `CHECKOUT` opens the feature's page) |
| ⌘/ | Rendered ↔ Source, and from a feature's page to its file in Source |
| ⌘1 / ⌘2 / ⌘3 | Project / Board / Agents |
| ⌘N | Put an idea in, from anywhere |
| ⌃` | Terminal |
| ⌘⇧I | Insert context into the terminal |
| ⌘S | Save |
| ⌘W | Close tab |

## Decided defaults

These were open questions. They're decided now so the work isn't blocked; change them only with a reason.

- **IDs** are free prefix plus number, unique across the repo, and never reused. A clash between branches is caught by `duplicate-id`; renumber the spec that has no ledger row.
- **Specs** live only inside feature files, under `## Specs`. There are no standalone spec files.
- **Status** is read only from the ledger. In v1 the app reads it and lints it, but never writes it.
- **Evidence** forms are `review PR #N`, `PR #N` and `deploy #N`. They're checked against the status for shape only; GitHub isn't called in v1.
- **The app writes** only files under `intent/` that the person edits in Source, and a file for each idea they put in (DESK-1). Fix with Claude edits on a branch. The app commits only when the owner sets up an agent, moves a mission, answers the Builder, agrees or drops what was discussed, or accepts a feature: the agent's file, the vision, the answer in its spec, the feature with its ledger rows, the reason in the idea's file, or the merge with its ledger rows. It never pushes. While the owner discusses something, the Shaper's draft of that one feature's file, and `became:` in the idea, are written in their checkout without a commit (SHAPE-1).
- **The factory writes** (DEC-ACCEPT-MERGES, RUN-2): each build has its own copy of the repo and its own branch, `plumb/FEATURE`, and commits there. In the owner's checkout only the owner's own words change anything: `plumb answer`, or Answer on a feature's page, commits them to the spec on `main`. The finished branch is put in the owner's repo without checking it out. `plumb accept`, or Accept on the page, merges it into `main` on the owner's yes, adds the ledger rows in a commit of their own, and removes the copy and the branch (ACCEPT-1). Nothing is ever pushed.
- **What starts and what rests** is kept beside the runs, for each repo, and not in it: whether the next feature starts by itself, whether the agents are paused, and what the owner last saw (DESK-3 to DESK-5).
- **Layout state** (open tabs, dock width, folded folders) is the app's own, not the repo's. It is kept per repo in `~/Library/Application Support/Plumb/state.json` (`$XDG_STATE_HOME/plumb` on Linux), never inside the repo.
