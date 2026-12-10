---
id: SHELL
goals: [FEELS-NATIVE, FAST-LOOP]
journey: open
milestone: M2
owner: hien
---

# Open a repo in a native window

Opening a folder shows its intent at once, in a quiet window that looks and feels like the person's editor.

## Purpose

First impressions decide whether Plumb stays open. The window has to be fast, calm, and laid out the same way every time.

## Specs

- **SHELL-1** Opening a folder shows the project panel, tabs, view switcher, right dock and status bar.
  - Done when: ⌘O on examples/shopfront shows the layout from the read screen, at the sizes in the design reference.
  - Follows: RULE-QUIET-LOOK
  - Needs: PARSE-1
- **SHELL-2** Each file in the project panel shows how many issues it has; clicking the count shows those issues.
  - Done when: checkout.md shows 2, and clicking it opens Issues filtered to that file.
  - Needs: SHELL-1, LINT-15
- **SHELL-3** Edits made outside Plumb show up within 200 ms.
  - Done when: saving a file in another editor updates the status bar count within 200 ms.
  - Follows: RULE-BUDGETS
  - Needs: PARSE-5
- **SHELL-4** The status bar shows issue counts, what the repo contains, and how long ago it was read.
  - Done when: examples/shopfront shows "9 issues · intent: 4 goals · 4 features · 11 specs · 5 rules".
  - Needs: SHELL-1
- **SHELL-5** Views that are not built yet show as disabled, with a "later" tooltip.
  - Done when: Board, Designs and Agent can't be clicked and show the tooltip on hover.
  - Follows: RULE-ONE-RESULT
  - Needs: SHELL-1
- **SHELL-6** ⌘P finds a file by name or a spec by ID.
  - Done when: typing CHECKOUT-5 and pressing Enter opens checkout.md at that spec.
  - Needs: SHELL-1
- **SHELL-7** Plumb opens fast and stays light.
  - Done when: cold start to first frame is under 300 ms, and the release app is under 30 MB.
  - Follows: RULE-BUDGETS, RULE-FEW-DEPS
  - Needs: SHELL-1
- **SHELL-8** Every control that appears in more than one place looks and behaves the same everywhere.
  - Done when: the gallery shows every shared control, and the shell screens use only those controls.
  - Follows: RULE-SAME-LOOK, RULE-QUIET-LOOK, RULE-UI-APART
  - Needs: SHELL-1
- **SHELL-9** Folders in the project panel fold and unfold on click, and the folder of the file being opened unfolds itself.
  - Done when: clicking `features/` hides its files and shows ▸, clicking it again shows them with ▾, and opening a file in a folded folder from ⌘P unfolds that folder.
  - Milestone: M10
  - Needs: SHELL-1
- **SHELL-10** The dock can be dragged from 300 px wide up to half the window.
  - Done when: on a 1440 px wide window the dock drags to 720 px and no wider, and to 300 px and no narrower.
  - Milestone: M10
  - Needs: SHELL-1
- **SHELL-11** Plumb reopens a repo the way it was left: open tabs, dock width and folded folders.
  - Done when: after quitting with three tabs open, the dock at 600 px and `_foundation/` folded, reopening the repo shows the same.
  - Milestone: M10
  - Follows: RULE-LOCAL-WRITES
  - Needs: SHELL-9, SHELL-10
- **SHELL-12** The project panel works from the keyboard.
  - Done when: with the panel focused, ↑ and ↓ move the selection, → and ← unfold and fold a folder, and Enter opens the file.
  - Milestone: M10
  - Needs: SHELL-9
- **SHELL-13** Double-clicking an empty part of the title bar does what macOS is set to do for title bars, which is zoom by default.
  - Done when: with the default macOS setting, double-clicking between the branch name and the view switcher fills the screen and a second double-click restores the old size; with the setting on Minimize the window goes to the Dock; double-clicking a view switcher button or the Terminal toggle only does what that control does.
  - Milestone: M13
  - Follows: RULE-ONE-RESULT
  - Needs: SHELL-1
