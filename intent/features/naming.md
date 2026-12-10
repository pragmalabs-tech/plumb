---
id: NAMING
goals: [FAST-LOOP]
journey: read
milestone: M9
owner: hien
---

# Goals, features and specs

Intent uses the words product people already use: a goal is the business idea with a number, a feature serves goals, and a spec is one thing that must be true for a user.

## Purpose

"Why" and "what" read like questions, not like things. A founder writes goals and a team reviews specs; the files, the app and the command line should say so. Decided by hien on 2026-12-10: the names change in the file format too, not only in the app.

## Specs

- **NAMING-1** Intent is written as goals, features and specs: goals in `intent/goals/`, features in `intent/features/` with `goals:` in their frontmatter, `## Purpose` for the prose and `## Specs` for the list.
  - Done when: examples/shopfront in the new layout gives the same 9 issues as today, with `orphan-goal` in place of `orphan-why`.
  - Decided by: DEC-NAMES
  - Follows: RULE-DETERMINISTIC, RULE-TOLERANT
- **NAMING-2** The app and the command line say goal, feature and spec everywhere a person reads them.
  - Done when: the status bar reads "3 goals · 11 features · N specs", the tree, hover card, Issues and `plumb` output never use why or what as a name, and `plumb lint --help` lists `orphan-goal`.
  - Needs: NAMING-1
  - Follows: RULE-ONE-ENGINE
- **NAMING-3** `plumb migrate` moves a repo from the old layout to the new one in a single step, touching only files under `intent/`.
  - Done when: on a copy of the v0.1 shopfront, `plumb migrate` gives files identical to the new fixture, a second run changes nothing, and no file outside `intent/` changes.
  - Needs: NAMING-1
  - Follows: RULE-LOCAL-WRITES, RULE-SAFE-FIX
- **NAMING-4** A repo still in the old layout gets one issue that says to run `plumb migrate`, not a pile of broken links.
  - Done when: linting the v0.1 shopfront reports exactly one `old-layout` error, and its fix line is `plumb migrate`.
  - Needs: NAMING-3
  - Follows: RULE-FIX-SUGGESTED
- **NAMING-5** The ledger and commits name specs: the ledger's first column is `Spec`, and a commit says which specs it makes true with `Spec: PARSE-3`.
  - Done when: Plumb's own ledger, CLAUDE.md, the fix guide and `scripts/release.sh` use `Spec`, and `plumb lint .` reads the renamed ledger with no issues.
  - Needs: NAMING-1
- **NAMING-6** Plumb's own intent is in the new layout, moved with `plumb migrate`.
  - Done when: `intent/goals/` and `intent/features/` hold Plumb's intent, `intent/why/` and `intent/what/` are gone, and `plumb lint .` reports no errors.
  - Needs: NAMING-3, NAMING-5

## Not doing

- Reading both layouts. One layout keeps the parser simple; old repos run `plumb migrate` once.
- Renaming `intent/`, IDs, `Done when`, `## Retired`, statuses, rules, designs or `<!-- intent: … -->` comments.

## Notes

The full mapping: `intent/why/` → `intent/goals/`, `intent/what/` → `intent/features/`, frontmatter `why:` → `goals:`, `## What` → `## Specs`, `## Why` in a feature → `## Purpose`, lint code `orphan-why` → `orphan-goal`, ledger column `What` → `Spec`, commit trailer `What:` → `Spec:`. The format version becomes v0.2 and the release v0.2.0, since old repos must migrate. format-spec gets a §11 entry for the mapping, and CLAUDE.md's "the format keeps its own names" changes with it.
