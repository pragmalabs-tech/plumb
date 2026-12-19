# Design reference

Each screen is 1440×900. The PNG shows the look (2×). The HTML has the exact sizes and colours; open it in a browser. The fonts load from Google Fonts.

The HTML of the four v1 screens (Read, Source, Tree, Issues) lives with Plumb's intent, in `intent/designs/` (`read.html`, `source.html`, `tree.html`, `issues.html`), so the specs they show link to them. Their PNGs, and both files of the later screens, stay in `design/screens/`.

**If a screen and the docs disagree, the docs win** (`docs/format-spec.md`, `docs/v1-scope.md`). Known differences:

- In `read`, CHECKOUT-6 already reads "Checking a coupon takes under 300 ms". In the fixture it still says "Redis", so that the `says-how` issue fires.
- In `10-design-linking`, the spec box shows `Design: ../designs/coupon-field.html`. The format uses the design name alone: `Design: coupon-field`.
- Board and Agents are views now, and look like `factory/` rather than `05-board-later` and `11-agent-kit-later`.
- Line numbers in the screens are illustrative.

## The factory's screens

`factory/` has the design the owner agreed for Project, Board, a feature's page, Agents and the top bar: a PNG for the look, and an HTML beside it. **For these screens the pictures set the parts and where they go**, over the older screens below. Their sizes are no longer theirs: the pictures were drawn larger than the first Plumb, like a web page, and these screens keep the first Plumb's sizes (LOOK-2), from the Sizes and Type tables below, with the colours of the tokens. What a control does is still in `docs/v1-scope.md` and the specs.

| File | What it shows |
|---|---|
| `project` | The graph from the vision to the features, coloured by kind, with whose turn it is |
| `project-feature`, `project-more`, `missions-order` | A feature chosen; a goal's whole list; the missions in order |
| `board` | The Master's line, and a column for each stage with who has it |
| `page-building`, `page-checking`, `page-accept` | A feature's page beside the board, while agents work and when it's done |
| `page-asks`, `page-failed`, `page-held` | The page when the Builder asks, when checks failed twice, and on hold |
| `page-discuss`, `page-change`, `page-no-fit` | The page in a discussion, when an agreed feature is changed, and when an idea doesn't fit |
| `since-you-left` | What happened while you were away |
| `agents-builder`, `agents-master` | The list of agents, and one agent's page |

The shop in them is made up. Show what the files and runs say, and leave out what doesn't exist:

- Money ("$1.80 of the $5 limit") is time: agents run on the owner's Claude plan.
- Scout and Coach, and the words about them, come when those agents do. Until then an idea waits for the owner to discuss it.
- "Teach this agent something", with Add skill, comes with the Coach.
- The list of files on the left isn't on these screens, and Project, Board and Agents don't show it. It's beside an open file.

### Where all three differ

| In the design | In Plumb | Why |
|---|---|---|
| Nothing under the screen | The status bar, 24 px high | It has the count of issues, which stays at the bottom of every screen (DESK-7), the branch, and how fresh the files are |
| A window of 1440 × 1000 to 1400 | 1440 × 900 in the pictures | It's the size Plumb opens with. What doesn't fit scrolls |
| Inter, Source Serif 4 and JetBrains Mono | The same where they're installed, else the nearest font of the Mac | Plumb brings no fonts of its own |

### Where the top bar differs

| In the design | In Plumb | Why |
|---|---|---|
| 59 px high, with 38 px buttons and a 38 px field, 14 px words, bold on the views and the count | 36 px high, with 24 px buttons and a 24 px field, 12 px words of normal weight; the repo's name 13 px | LOOK-2: the look of the first Plumb |
| "8 need you" is a filled orange button | Orange words on a dark tag, as high as the buttons | LOOK-2: it calls you without shouting. A tag in the colours of an issue |
| It begins at the left edge | 78 px are free there | The Mac's three buttons are in it |
| "Plumb" at the left | The repo's name | It's the repo that is open |
| "Since you left" is always there | Only when something changed | DESK-5: it doesn't show when nothing changed |
| "3 need you" | "Nothing needs you", without the colour, when nothing does | There is nothing to press |
| "Pause agents" does it | It opens two choices. While they're paused it reads "Resume agents" | DESK-4: what runs finishes its step or stops, as you choose |
| Add idea is always there | Not in a window narrower than 1160 px | The field keeps its room, and Enter does the same |
| Nothing starts the next feature by itself | "Start the next one by itself" on the Master's line of Board | DESK-3. It's beside the words that say what is next |
| No issues, branch or terminal | They're in the status bar and in the menu | DESK-6, DESK-7 |

### Where "Since you left" differs

| In the design | In Plumb | Why |
|---|---|---|
| Spent | Not there | Agents run on the owner's Claude plan |
| A field to discuss | Not there | Each line opens its feature, and the field is on its page |
| A sentence about what each agent did, with other IDs as links | What the feature is at now, with a question or the Master's reason in full. Only the feature at the start is a link | That is what the runs and the files say |
| "1 of 2 specs passed" | "is being checked." | A check's result is known when all of them have run |
| Finished, Moving, and what waits | Also On hold, when the Master held something or it waits for another thing than before | It changed too (DESK-5) |
| The title 26 px, the parts' names 18 px, the lines 16 px | The head of a feature's page: a 16 px title and a 24 px close button. The parts' names 15 px and the lines 15 px, as the file's text on that page | It's in the place of a feature's page, with its sizes (LOOK-2) |

### Where Project differs

| In the design | In Plumb | Why |
|---|---|---|
| "Behind", "Not started" on missions and goals | "2 of 5 done" | No file says how a goal's number is doing |
| The vision's name is its sentence | Its name, with its sentence under it | `vision.md` has both |
| 3 features under a goal | Up to 6 | PROJECT-4 |
| "Executing" in orange when an agent asks | "Executing · asks you" | Colour is never the only sign (PROJECT-2) |
| 2 specs, then "… 3 more specs" | The same, but all 3 when there are 3 | The line takes as much room as the third spec |
| The text size stays | In a window narrower than 1274 px it opens just small enough for its whole width | Every column is in view at first |
| The page beside the graph is 540 px wide | The same in a window of 1440, and less in a narrower one | The goal whose page it is stays in view |
| The words about the lines are beside the legend | Under it, when the window is narrower than 1440 and a page is open | There is no room beside it |
| The graph stays where it is when a page opens | It moves only as far as needed to show what the design shows: the vision, the mission and the goal whole, and the starts of the features. In a narrower window it gets smaller too, and it's as before when the page closes | A window is lower than the design's 1400 px |
| The headings move with the graph | They stay at the top | A long graph has parents far from its first feature |
| − and + | Also Fit | It shows all of it again (`docs/v1-scope.md`) |
| With a feature chosen, the rest stays as bright | What it isn't joined to steps back | The lines are PROJECT-3's |
| With a feature chosen, the lines don't change | Only its own lines show, with arrows to what is needed, on both sides | PROJECT-3 |
| Names in a box 14 px, a spec's line 12.5, the headings 14 | 13 px, a spec's line 12, the headings 13 | LOOK-2: text is 12–13 px |
| A mission's and the vision's name in the serif, about 15 px | The same, 15 px | It's a sentence, read as prose, which is 15–16 px (Type, below). At 13 the serif reads smaller than the names beside it |
| −, + and Fit are 34 px | 24 px buttons; − and + are square | LOOK-2 |
| A page's title is 26 px, and its close button 34 px | 16 px and 24 px | A goal's and the vision's page have the head of a feature's page, which has the first Plumb's sizes (LOOK-2) |
| A goal's list: a 38 px field, 32 px stage buttons, a 16 px heading | 24 px for both, a 13 px heading | LOOK-2 |
| A goal's page has its number and its text | Only its name, its file and its list | No spec asks for the rest yet. The list is PROJECT-4's |
| The vision's page has all its text, and a box to discuss it | Its missions in order, and its sentence | SHAPE discusses ideas and features, and no spec asks for the rest yet |
| Missions move only on the vision's page | Also on a mission, with the mouse on it or when it's chosen | It was there first, and works with ⌥↑ and ⌥↓ |
| The search looks at names and IDs | At stages too | PROJECT-4's list was built so |

### Where Board differs

| In the design | In Plumb | Why |
|---|---|---|
| "Scout sorts it" over Idea | "Nobody yet" | Scout doesn't exist yet |
| "Suggested by Scout" on an idea | "Waits for a feature" | The same |
| "Needs your answer", "Builder is working", "Can run now", "Merged" | What exactly: the question, the step and its time, "Next to build", the day it was done | BOARD-2 |
| A build that failed twice is in Executing | It's in Checking | It's the stage that `plumb show` gives (BOARD-1) |
| A hold is always for work that isn't done | Also the Master's own reason, or errors in its specs | Those hold a feature too (MASTER-1) |
| The Master's line names every hold | Two, and how many more | The line stays short. Each card has its reason |
| The whole board scrolls | Each column scrolls under its heading | Whose turn it is stays in view |
| "… 3 more" opens nothing that is drawn | It shows the whole column, and then reads "Show fewer" | `docs/v1-scope.md` |
| A card's words 13.5 px, its last line 12.5; a heading 14 px; the Master's line 14 px | 13 px, its last line 12; a heading 13 px; the Master's line 13 px | LOOK-2: text is 12–13 px |

### Where a feature's page differs

In each picture the large frame is a screen to compare. Under it, `page` has six small ones: the other ways in, and Source. `page-asks` has the pages of a feature that failed twice and of one that the Master holds, then those of a discussion: an idea nobody has discussed yet (`page-no-fit`), the Shaper's question (`page-discuss`), and what depends on a built feature before it's opened again (`page-change`), as large as they are. `page-accept` has those of one being checked and of one that waits for others, as large as they are. `page-ready` has the page of a feature that can be started, and under it the same page while another is built and while the agents are paused, and one that isn't ready. The `.steps` files in `crates/plumb-app/shots/` say what each is.

The pictures set the page's parts and where they go. Its sizes are the first Plumb's (LOOK-2), so these differ from every `page-` picture:

| In the design | In Plumb | Why |
|---|---|---|
| Buttons 38 to 42 px high, with 14 px words, bold on Answer, Accept and Send | 24 px high, with 12 px words of normal weight | LOOK-2: the look of the first Plumb |
| The field for your words is 42 px high | As high as the buttons beside it, 24 px, until it grows with what you type | LOOK-2 |
| Text 13.5 to 14 px, and 16 to 18 px for a question and the name of a part | 13 px, and the name of a part or a question 13 px bold; IDs, steps and proofs 12 px | LOOK-2: text is 12–13 px |
| The title 26 px | 16 px, in the serif | It reads as prose, which is 15–16 px in Read (Type, below). At 13 it would be no larger than the text |
| Purpose, Goal and Specs, from the file, 16 px with 18 px headings | 15 px, headings bold | It's the file as written, in the size of Read's prose (Type, below) |
| Close is 34 px square | A 24 px button | LOOK-2 |
| Answers, ticks and boxes with room inside | Less room: 6 px above and below an answer, 10 to 12 px inside a box | They stay as high as the buttons around them |

| In the design | In Plumb | Why |
|---|---|---|
| "Discuss or change this" is always there | Not while the Shaper works or asks, or while the feature is built | A question has its own field, and what is built can't change under the Builder |
| No page of a feature that is ready, and no way to start one | Build, where "Change what this does" is. When it can't be pressed, the reason is beside it | PAGE-7 |
| "Change what this does" | Not there | The field at the bottom does it: Send shows what depends on it first |
| Only the file's name under the title | A Source button beside it | The source is one click away (PAGE-1) |
| "Executing" in orange when the Builder asks | "Executing · asks you" | Colour is never the only sign, as in Project |
| An answer is a few options with a reason for each | What the Builder suggests, and "Something else" with a field | The Builder gives one suggestion, and any other answer can be typed (PAGE-3) |
| "Stop this work" beside Answer | Not there | Nothing works while the Builder waits, and `plumb stop` refuses it too |
| Nothing about which spec a question is about | One line that says so | The answer is written in that spec |
| Steps in sentences ("Making the change") | What the agent did: the tool, and the file or command | It's what Claude Code tells, and what the card on Board says |
| 2 steps done and 2 to come | The 6 newest, with the earlier ones a click away, and one to come | A real build has hundreds, and only what comes after it is known |
| "$1.80 of the $5 limit" | "12 min of the 2 h 00 min limit" | Agents run on the owner's Claude plan |
| While it's checked, "What the Validator found": each spec with Passed or Checking | "What the Validator is doing": the checks as steps, done and now, with the time and Stop | A check's result is known when all of them have run, and PAGE-2 has the steps, the time and Stop for every agent |
| After two failed checks, a question with two options, a recommendation, Answer and "Stop this work" | "It failed its checks twice", a field for your words, and Send back | PAGE-5 has Send back there. Nobody asks or suggests anything then: the Builder has handed over, and the Validator only says what isn't proven |
| "Executing" after two failed checks | "Checking · asks you" | It's the stage that `plumb show` gives, as on Board |
| A picture is only looked at | A click opens it at its full size | A picture of a whole screen can't be read that small |
| "Nothing else changed" in the recommendation | What only you can check, and how many commits `main` has since then | It's what `plumb accept` says. The rest is in the change |
| Accept and Send back, side by side | Accept beside "See the change"; Send back under them, beside a field for your words | PAGE-4: the change is one click away, and the Builder gets your words |
| No issues, designs or session | Its issues and its designs under "Master says", each a link, and "Open session in terminal" when the run has a session that nobody works in | DESK-6 |
| The file's name is only a name | A click opens the file to read | DESK-6 |
| Nothing to tick | What only you can check, each with its `Done when` | PAGE-4 |
| A result is a sentence | Also each check, how it went and the line that shows it. When a check fails, only that | PAGE-4. The Validator judges only checks that passed |
| One result after two failed checks, under "What the Validator found" | Both, under "… the first time" and "… the last time" | PAGE-5 |
| A hold shows only in "Master says" | The same when it waits for others. The Master's own reason is also in a box with Lift | PAGE-5: the way out is beside the reason. Only the Master's own hold can be lifted |
| "Hold. SAVE-CARD must be done first." | "Hold. Waits for SAVE-CARD." | The same words as on its card |
| Nothing for a run that broke off, was stopped or ran out of time | The same box, with the reason and Go on | PAGE-5 |
| Purpose has one sentence | The text under the title, and then what is under Purpose in the file | Most files say it in one of those |
| A spec has its `Done when` | Every line under it, as written, and "nobody has said yet" where it names no `Done when` or no check | PAGE-1 |
| An ID touches its stage under Needs first and Unlocks ("CHECKOUTDone") | A small gap between them | They are two words |
| A link inside a sentence has dots under it | A thin line | GPUI draws only a solid or a wavy line under running text. The goal's ID stands alone, so its dots are painted |
| "Nothing" and one line for an idea | Also the file's other parts, such as Not doing and Notes | It's the whole file to read |

### Where a discussion differs

The large frame of `page-discuss` is the Shaper's question. Under it are two pages as large as they are: what depends on a feature before it's opened again (`page-change`), and that page after the Shaper changed a spec.

| In the design | In Plumb | Why |
|---|---|---|
| "Discussion" in orange when the Shaper asks | "Discussion · asks you" | Colour is never the only sign, as in Project |
| Only the choices | "Recommended" beside one of them, and it's picked at first | SHAPE-2: the recommended one is marked |
| No room for another answer in the box | "Something else", with a field | SHAPE-2 |
| Nothing the Shaper says beside its question | One or two sentences under the question | The owner hears what it wrote |
| Drop it on every discussion | Only for what began as an idea. Something that was agreed has "Leave it as it was" | The idea is what keeps the reason, and what was agreed goes back to what it was |
| Nothing for Agree | A box "Is this what you want?" with Agree, and lint's errors over it | SHAPE-4 |
| Drop it asks nothing | It asks for the reason first | SHAPE-4 |
| Only a spec's sentence has Before and Now | Also its `Done when` and its other lines, each with its name | SHAPE-3 |
| "These depend on it" | The features that need it, and the specs linked to its specs | SHAPE-5 |
| "What customers have today keeps working until you accept the new version" | "What is merged stays as it is until you accept the new version". For what isn't built yet, that nothing starts while it's discussed | Not every product has customers |
| An idea that fits no mission has "Fits no mission" on its card, Scout as its agent and a box with Drop it and "Discuss it anyway" | The same page, with "What should come of it?", the field and Drop it. Once it's discussed and serves no goal, the Shaper asks which goal it should serve or whether to drop it | Scout finds the goal before anyone asks, and it doesn't exist yet |
| "These depend on it" names the features once | A feature that only needs it through a spec is named, and so is that spec | SHAPE-5 lists both |
| "Its specs go back to you to agree again" | "Each spec that changes comes back to you to agree again" | What is built and stays as it was stays built |
| "Finished" as the agent of a feature that is done, and "Finished. Features that need it may start." | "Nobody. It's merged." and "Nothing more. It's done." | The page said so before |
| Send looks the same when there is nothing to send | It's paler then, as every button that is off | It can't be pressed |
| The message is one line | The field grows to 6 lines, and has a blue border while you type | What and why take more than a line |
| "The Scout is looking for the goal this serves" | "Not known yet. The Shaper looks for the goal it serves." | The same |

### Where Agents differs

| In the design | In Plumb | Why |
|---|---|---|
| Six agents | Master, Shaper, Builder and Validator | Scout and Coach don't exist yet |
| A build that failed twice is in the Builder's list | It isn't | What an agent has is the same as in `plumb runs`, and that build waits for you (AGENTS-1) |
| "Builder is working" | The step and its time, as in `plumb runs`. In the pictures the time is left out | AGENTS-1. Two pictures must be the same |
| "Opus 5.5" | "Opus", and "Default" when its file names none | The names in the file always mean the newest one |
| Only Model beside the name | Time limit too | AGENTS-2 |
| Nothing for Claude's own tools | A part for them, under the MCP servers | AGENTS-2 |
| "Teach this agent something" | Not there | It comes with the Coach |
| A skill's and a server's name is a sentence, and where it came from is under it | The name in the repo, and what it does or the command that starts it | It's what `.claude/skills/` and `.mcp.json` say (AGENTS-3, AGENTS-4) |
| "Must never" is one sentence | One line for each thing | AGENTS-1 lists them all |
| A row in Working on opens its page | It does nothing | PAGE-1 opens it from Project, Board and ⌘P |
| The Master: "Can run. Everything it needs is done." | "Can run.", with its place in the queue, and for a hold the reason on its card | The board and this page say the same |
| The agent's name 28 px; text 14 to 15 px; Model a 38 px field with 14 px words | The name 16 px in the serif, as a page's title; text 13 px, a part's name 13 px bold; Model and Time limit 24 px fields with 12 px words | LOOK-2: the look of the first Plumb |

## Screens

| File | v1 | What it shows |
|---|---|---|
| `01-read` | **M3, M4** | Rendered Markdown with parsed links, status pills, the hover card, and the Terminal tab in the right dock |
| `02-source` | **M3** | Source editor with status inlays, lint underlines, the Problems panel, and the Intent tab in the dock |
| `03-tree` | **M5**, until DESK-6 | goal → feature → spec graph, and the Selected tab in the dock. Project took its place |
| `04-issues` | **M6** | Issues grouped by code, and the Fix with Claude tab (context chips, prompt, what happens, buttons). Both are in the dock since DESK-7, one after the other, and a row has its message under its ID |
| `05-board-later` | later | Specs in columns by status |
| `06-ledger-later` | later | Rendered ledger and the GitHub Action log |
| `07-designs-later` | later | Gallery of designs with their links |
| `08-design-file-later` | later | A design rendered by state, with its parsed links |
| `09-component-later` | later | A component page with variants and change impact |
| `10-design-linking-later` | later | Diagram of how specs, designs, components and tokens link |
| `11-agent-kit-later` | later | Skills, subagents, commands, hooks and context files for coding agents |

## Look

Native and quiet, like Zed. No shadows except the hover card, no big radii, and no web-style cards in the chrome.

| Token | Value | Use |
|---|---|---|
| bg.app | `#111214` | behind the window |
| bg.editor | `#191A1D` | main view, active tab |
| bg.panel | `#1E2024` | project panel, dock, tab strip |
| bg.chrome | `#232529` | title bar, status bar, buttons |
| bg.selected | `#2A3550` | selected row |
| bg.hover-row | `#252A36` | selected issue row, with a 2 px left bar in accent |
| selection | accent at 30% | selected text in Read, drawn over the text |
| border | `#2E3138` | all 1 px separators |
| border.strong | `#383B43` | button borders |
| text | `#E3E5E8` | primary |
| text.muted | `#9DA3AE` | secondary, captions |
| text.faint | `#6B7280` | tertiary, punctuation |
| accent | `#8AB4F8` | links, active tab underline |
| link | `#AECBFA`, dotted underline `#6B7FAF` | parsed links in rendered text |
| id | `#F2B28A` | IDs in mono |
| warn | `#E8925A` | issues, clashes, wavy underline |
| status idea | bg `#26282D`, fg `#C5C9D0` | pill |
| status agreed | bg `#1F2A44`, fg `#AECBFA` | pill |
| status built | bg `#2A2140`, fg `#D6C8F7` | pill |
| status live | bg `#1B2A20`, fg `#9FD3A8` | pill |

A feature's stage has the colour of whose turn it is. The stage is always in words too. On Project the pill has it. On Board it's the line under a column's heading, in the colour of the dot, and a card that is yours has a 1 px border in `#E8925A` and its last line in `#F0A878`.

| Whose turn | Stages | Pill | Dot |
|---|---|---|---|
| yours | Discussion, Accept, and anything that asks you | `#111214` on `#E8925A`, and a 2 px border on the box | `#E8925A` |
| the agents' | Ready, Executing, Checking | `#D3E2FC` on `#2B4272` | `#5B86D6` |
| waiting | Idea, Decided | `#E3E5E8` on `#3B3F48` | `#7A808C` |
| done | Done | `#BFE8C8` on `#24482F` | `#5FA873` |

Each kind of thing has its own colour, for its box, its ID and its heading:

| Kind | Box | ID and heading |
|---|---|---|
| Vision | `#2C2E33` | `#F1F2F4` |
| Mission | `#2B2340` | `#C3ABF5` |
| Goal | `#1B2943` | `#8AB4F8` |
| Feature | `#142D2D` | `#5CC8C2` |

### Type

| Use | Font |
|---|---|
| UI | Inter (system UI font is fine), 12–13 px |
| Captions | 11 px, weight 600, letter-spacing 0.05em, uppercase |
| Rendered prose | Source Serif 4, 15–16 px. Headings are serif, weight 600 |
| IDs, paths, code, terminal | JetBrains Mono, 12 px |

### Sizes

| Element | Size |
|---|---|
| Top bar | 36 px, also on the factory's screens (LOOK-2) |
| Tab strip and dock header | 32 px |
| Status bar | 24 px |
| Project panel | 240 px |
| Dock | 300 px to half the window, resizable |
| Buttons | 24 px high, 4 px radius, 12 px words of normal weight, on every screen (LOOK-2) |
| Fields and choices | As high as a button, 12 px words |
| What needs you | Orange words (`warn`) on a dark tag (`#3A2618`), as high as a button. Never a filled button |
| Pills | 9 px radius |
