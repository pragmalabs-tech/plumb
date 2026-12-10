---
id: MENU
goals: [FEELS-NATIVE]
journey: read
milestone: M10
owner: hien
---

# Right-click menus

Right-clicking a tab, a file, a tree node or a link shows the actions for that thing, as every native app does.

## Purpose

People right-click before they look for a button. Today nothing happens, so actions like copying a path or closing other tabs have no home.

## Specs

- **MENU-1** Right-clicking a tab shows Close, Close others, Close to the right, Copy path and Reveal in project panel.
  - Done when: with three tabs open, Close others on the middle one leaves only that tab, and Copy path puts its repo-relative path on the clipboard.
  - Follows: RULE-ONE-RESULT, RULE-QUIET-LOOK
  - Needs: SHELL-1
- **MENU-2** Right-clicking a file in the project panel shows Open, Open in Source, Copy path, Send to terminal and Reveal in Finder.
  - Done when: Send to terminal types the file's path at the prompt without pressing Enter, and Reveal in Finder selects the file in Finder.
  - Follows: RULE-ONE-RESULT, RULE-REAL-SHELL
  - Needs: SHELL-1, TERM-1
- **MENU-3** Right-clicking a tree node or a link in Read shows Open, Show in tree, Copy ID and Send to terminal, the same actions as the hover card.
  - Done when: right-clicking CHECKOUT-5 in Read and in the tree shows the same items, and Copy ID copies "CHECKOUT-5".
  - Follows: RULE-SAME-LOOK, RULE-ONE-RESULT
  - Needs: READ-3, TREE-3
- **MENU-4** Every menu works from the keyboard and closes the way a native menu does.
  - Done when: arrows move the highlight, Enter runs the item, and Esc or a click outside closes the menu with nothing run.
  - Follows: RULE-SAME-LOOK, RULE-QUIET-LOOK

## Notes

The menu is a new `plumb-ui` primitive and goes in the gallery. Each item gets its one-line result in docs/v1-scope.md before it is built.
