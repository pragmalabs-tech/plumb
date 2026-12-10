---
id: FIX
goals: [FAST-LOOP]
journey: fix
milestone: M6
owner: hien
---

# Fix issues with Claude

Every issue can be turned into a ready prompt for Claude, run on its own branch, and seen to go away.

## Purpose

This is the end of the loop: problem → fix → re-check. Each step the person has to do by hand is a step where the fix gets dropped.

## Specs

- **FIX-1** The Issues view groups issues by code, with a count per group, and groups can be folded.
  - Done when: examples/shopfront shows nine groups of one, and clicking a header folds it.
  - Design: issues
  - Needs: SHELL-1, LINT-15
- **FIX-2** Selecting an issue fills the Fix tab with the files involved and an editable prompt for that kind of issue.
  - Done when: selecting the clash shows checkout.md, referral-credit.md and rules.md as chips, and the clash prompt.
  - Follows: RULE-FIX-SUGGESTED
  - Needs: FIX-1
- **FIX-3** Each kind of issue has its own prompt, taken from the fix guide, and the person can edit it before sending.
  - Done when: selecting a says-how issue shows the says-how prompt from the fix guide, and edits to it are what Claude receives.
  - Follows: RULE-FIX-SUGGESTED
  - Needs: FIX-2, GUIDE-7
- **FIX-4** Send to Claude opens a terminal tab on a new branch and starts Claude with the prompt, allowed to change only intent files.
  - Done when: the tab runs on branch intent/fix-clash-CHECKOUT-5, and a request to edit a file outside intent/ is refused.
  - Follows: RULE-LOCAL-WRITES, RULE-REAL-SHELL, RULE-SAFE-FIX
  - Needs: FIX-2, TERM-7
- **FIX-5** When Claude stops, the issue disappears if it was fixed.
  - Done when: after Claude fixes CHECKOUT-6, its says-how issue is gone without any click.
  - Needs: FIX-4, SHELL-3
- **FIX-6** Copy prompt copies the prompt with its file list.
  - Done when: the clipboard holds the prompt followed by the @-file list.
  - Needs: FIX-2
- **FIX-7** Ignore… asks for confirmation, then silences the issue, which is still counted as ignored.
  - Done when: after ignoring, the issue is hidden and the status bar shows "1 ignored".
  - Follows: RULE-LOCAL-WRITES
  - Needs: FIX-1, LINT-14
- **FIX-8** Plumb itself never commits or pushes.
  - Done when: no action in Plumb creates a commit or pushes a branch; committing stays the person's job.
  - Follows: RULE-LOCAL-WRITES
