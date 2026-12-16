# Design reference

Each screen is 1440×900. The PNG shows the look (2×). The HTML has the exact sizes and colours; open it in a browser. The fonts load from Google Fonts.

The HTML of the four v1 screens (Read, Source, Tree, Issues) lives with Plumb's intent, in `intent/designs/` (`read.html`, `source.html`, `tree.html`, `issues.html`), so the specs they show link to them. Their PNGs, and both files of the later screens, stay in `design/screens/`.

**If a screen and the docs disagree, the docs win** (`docs/format-spec.md`, `docs/v1-scope.md`). Known differences:

- In `read`, CHECKOUT-6 already reads "Checking a coupon takes under 300 ms". In the fixture it still says "Redis", so that the `says-how` issue fires.
- In `10-design-linking`, the spec box shows `Design: ../designs/coupon-field.html`. The format uses the design name alone: `Design: coupon-field`.
- Board and Agents are views now, and show what `docs/v1-scope.md` says rather than what `05-board-later` and `11-agent-kit-later` draw. The board has features by stage, not specs by status.
- Line numbers in the screens are illustrative.

## The factory's screens

`factory/` has the design the owner agreed for Project, Board, a feature's page, Agents and the top bar: a PNG for the look, and an HTML with the exact sizes and colours. **For these screens it wins over everything else in this file**, also over the tokens, sizes and older screens below. What a control does is still in `docs/v1-scope.md` and the specs.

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
- Scout, Shaper and Coach, and the words about them, come when those agents do. Until then an idea waits for a feature.
- "Teach this agent something", with Add skill, comes with the Coach.
- The list of files on the left isn't on these screens. It stays beside an open file until DESK.
- A part that another feature's spec covers comes with that feature: the top bar with DESK, the discussion box with SHAPE.

### Where Project differs

| In the design | In Plumb | Why |
|---|---|---|
| The new top bar, and no file list | The old ones | They are DESK's |
| "Behind", "Not started" on missions and goals | "2 of 5 done" | No file says how a goal's number is doing |
| The vision's name is its sentence | Its name, with its sentence under it | `vision.md` has both |
| 3 features under a goal | Up to 6 | PROJECT-4 |
| "Executing" in orange when an agent asks | "Executing · asks you" | Colour is never the only sign (PROJECT-2) |
| 2 specs, then "… 3 more specs" | The same, but all 3 when there are 3 | The line takes as much room as the third spec |
| The text size stays | It opens just small enough for its whole width, about 94% in a window of 1440 | The file list takes 240 px |
| The page beside the graph is 540 px wide | 35% of the room beside the file list: 420 px in a window of 1440 | With the file list there, 540 px would cover the goal whose page it is |
| The words about the lines are beside the legend | Under it, when a page is open | There is no room beside it, again for the file list |
| The graph stays where it is when a page opens | It moves and gets smaller only as far as needed to show what the design shows: the vision, the mission and the goal whole, and the starts of the features. It's as before when the page closes | A window is lower than the design's 1400 px, and the file list takes 240 px of its width |
| The headings move with the graph | They stay at the top | A long graph has parents far from its first feature |
| − and + | Also Fit | It shows all of it again (`docs/v1-scope.md`) |
| A chosen feature opens its page | Its file opens with a double-click; what it isn't joined to steps back | The page is PAGE's, and the lines are PROJECT-3's |
| With a feature chosen, the lines don't change | Only its own lines show, with arrows to what is needed, on both sides | PROJECT-3 |
| A goal's page has its number and its text | Only its name, its file and its list | The page is PAGE's. The list is PROJECT-4's |
| The vision's page has all its text, and a box to discuss it | Its missions in order, and its sentence | The rest is PAGE's and SHAPE's |
| Missions move only on the vision's page | Also on a mission, with the mouse on it or when it's chosen | It was there first, and works with ⌥↑ and ⌥↓ |
| The search looks at names and IDs | At stages too | PROJECT-4's list was built so |

## Screens

| File | v1 | What it shows |
|---|---|---|
| `01-read` | **M3, M4** | Rendered Markdown with parsed links, status pills, the hover card, and the Terminal tab in the right dock |
| `02-source` | **M3** | Source editor with status inlays, lint underlines, the Problems panel, and the Intent tab in the dock |
| `03-tree` | **M5** | goal → feature → spec graph, and the Selected tab in the dock |
| `04-issues` | **M6** | Issues grouped by code, and the Fix with Claude tab (context chips, prompt, what happens, buttons) |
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

A feature's stage has the colour of whose turn it is. The stage is always in words too. On Project they are the ones of `factory/`, below; Board has the older ones until LOOK-1: warn on `#3A2618`, and the status colours built, idea and live.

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
| Title bar | 36 px |
| Tab strip and dock header | 32 px |
| Status bar | 24 px |
| Project panel | 240 px |
| Dock | 300 px to half the window, resizable |
| Buttons | 24 px high, 4 px radius |
| Pills | 9 px radius |
