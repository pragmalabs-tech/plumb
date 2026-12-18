---
id: LOOK
goals: [STEER-BY-SPECS, FAST-LOOP]
journey: read
milestone: M17
owner: hien
---

# The app looks like the agreed design

Project, Board and Agents have the layout and colours that the owner agreed on the canvas.

## Purpose

The first Board and Agents did what their specs said and still weren't what the owner had agreed, because no spec named the design.

## Specs

- **LOOK-1** Project, Board and Agents look like the agreed design.
  - Done when: pictures of Project, Board and Agents have the same parts and places as `project`, `board` and `agents-builder` in `design/factory/`, with the colours and sizes of LOOK-2, and any difference is listed in `design/README.md` with its reason.
  - Checked by: shot project
  - Checked by: shot board
  - Checked by: shot agents
  - Follows: RULE-QUIET-LOOK, RULE-SAME-LOOK
  - Needs: PROJECT-1, BOARD-1, AGENTS-1
- **LOOK-2** Plumb keeps the look of its first version on the new screens.
  - Done when: on Project, Board, Agents, a feature's page and the top bar, buttons are 24 px high with 12 px text of normal weight, fields are as high as the buttons, the top bar is 36 px, text is 12–13 px, and the count of what needs you is orange text on a dark tag, not a filled button; colours are the tokens in `design/README.md`, whose Sizes table says so. The pictures in `design/factory/` still set the parts and where they go, but no longer their sizes.
  - Checked by: shot project
  - Checked by: shot board
  - Checked by: shot agents
  - Checked by: shot page
  - Checked by: hand: hien
  - Follows: RULE-QUIET-LOOK, RULE-SAME-LOOK
  - Needs: LOOK-1, PAGE-6, DESK-1

## Notes

A feature's page has the same spec in PAGE-6.

The pictures on the canvas were drawn larger than the first Plumb, like a web page, and the owner preferred the first look (2026-12-18): LOOK-2 keeps the new screens and draws them with the first version's sizes. The top bar is DESK's: until it is built, the old one stays.

The list of files on the left isn't in the design, so Project, Board and Agents don't show it (the owner, 2026-12-16): Plumb has read the files already, and the graph shows what is in them. It stays beside an open file until DESK-6, and opening a node's file still works.
