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
  - Done when: pictures of Project, Board and Agents have the same parts, places, colours and text sizes as `project`, `board` and `agents-builder` in `design/factory/`, and any difference is listed in `design/README.md` with its reason.
  - Checked by: shot project
  - Checked by: shot board
  - Checked by: shot agents
  - Follows: RULE-QUIET-LOOK, RULE-SAME-LOOK
  - Needs: PROJECT-1, BOARD-1, AGENTS-1

## Notes

A feature's page has the same spec in PAGE-6. The top bar is DESK's: until it is built, the old one stays.

The list of files on the left isn't in the design, so Project, Board and Agents don't show it (the owner, 2026-12-16): Plumb has read the files already, and the graph shows what is in them. It stays beside an open file until DESK-6, and opening a node's file still works.
