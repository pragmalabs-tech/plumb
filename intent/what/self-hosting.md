---
id: SELF
why: [SELF-HOSTED]
journey: lint
milestone: M1
owner: hien
---

# Plumb runs on its own intent

Plumb's plan is written in the format it reads, checked on every change, and fixed with Plumb itself.

## Why

If the format can't describe Plumb, it can't describe anyone's product. Using it daily is the fastest way to find what the format or the app gets wrong.

## What

- **SELF-1** Plumb's own intent passes `plumb lint` with no errors on every change.
  - Done when: CI runs the check on every pull request and fails on any error.
  - Needs: CLI-6
- **SELF-2** When a doc that a rule comes from changes, the rule is flagged for a recheck.
  - Done when: editing the budgets section of the architecture doc reports source-changed on RULE-BUDGETS.
  - Needs: LINT-10
- **SELF-3** Every merged change says which whats it makes true, and the ledger shows them as built with evidence.
  - Done when: each built M1 what has a ledger row with PR or commit evidence, and that PR or commit carries a matching What trailer.
  - Needs: SELF-1
- **SELF-4** Opening this repo in Plumb shows its own plan as a tree, in build order.
  - Done when: the Tree view of this repo shows the three whys and every feature, with needs lines between whats.
  - Needs: TREE-1
  - Milestone: M5
- **SELF-5** Problems found while using Plumb on itself become whats or issues here, not notes in chat.
  - Done when: each milestone review adds its findings as new whats or fixes in intent/.

## Notes

The loop is described in the [architecture](../../docs/architecture.md), section 9.
