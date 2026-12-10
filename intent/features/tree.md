---
id: TREE
goals: [FAST-LOOP]
journey: read
milestone: M5
owner: hien
---

# See goal, feature and spec as a tree

The whole repo's intent on one screen: which specs serve which goals, and where they clash.

## Purpose

Files show one feature at a time. Deciding what to fix first needs the whole picture.

## Specs

- **TREE-1** The tree shows every goal, the features that serve it, and their specs, each spec with its status.
  - Done when: examples/shopfront shows 4 goals, 4 features and the active specs with their status pills.
  - Design: tree
  - Needs: SHELL-1, PARSE-6
- **TREE-2** Specs in a clash have an orange border.
  - Done when: CHECKOUT-5 and REFERRAL-2 have the border, and no other spec does.
  - Needs: TREE-1
- **TREE-3** Clicking a node shows its details in the dock; double-clicking opens it in Read.
  - Done when: clicking GROW-ORDERS fills the Selected tab, and double-clicking opens grow-paid-orders.md.
  - Needs: TREE-1
- **TREE-4** Lines between nodes always match the files.
  - Done when: removing a goal from a feature's frontmatter and saving removes that line from the tree.
  - Needs: TREE-1, SOURCE-4
- **TREE-5** Every node shows its title and line in full or ending in "…", never cut off at the top or bottom; the full text is in the Selected tab.
  - Done when: in Plumb's own tree, FAST-LOOP, FEELS-NATIVE and SELF-HOSTED show their whole title and target line with nothing cut vertically, and a feature title too long for its box ends in "…".
  - Milestone: M10
  - Follows: RULE-QUIET-LOOK
  - Needs: TREE-1
- **TREE-6** Show in tree scrolls the tree so the selected node is in view.
  - Done when: Show in tree on FEELS-NATIVE, whose box is below the first screen, shows it selected without scrolling by hand.
  - Milestone: M10
  - Needs: TREE-3, READ-3
