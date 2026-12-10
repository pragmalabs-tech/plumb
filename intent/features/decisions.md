---
id: DECIDE
goals: [FAST-LOOP, SELF-HOSTED]
journey: edit
milestone: M11
owner: hien
---

# Decisions with a home

A decision is written once, with the question, the options, the choice, who made it and when, and the specs it shaped link back to it.

## Purpose

Decisions end up scattered: in docs/progress.md, in format-spec §11, in commit messages, in chat. Months later nobody can answer "why is it like this, and who decided?" without digging through history.

## Specs

- **DECIDE-1** A decision is a file in the intent folder with an ID, the question, the options, the choice, who decided and the date.
  - Done when: a decision file for the goal, feature and spec names shows its question, three options, the choice, "hien" and 2026-12-10 in Read, and one without a choice is shown as open.
  - Follows: RULE-TOLERANT
- **DECIDE-2** A spec names the decision that shaped it with `Decided by:`, and the decision lists every spec that names it.
  - Done when: NAMING-1 with `Decided by: DEC-NAMES` shows NAMING-1 in that decision's Links tab, and a missing decision ID reports `broken-link`.
  - Needs: DECIDE-1
- **DECIDE-3** Open decisions are listed in Issues, so a question is not forgotten while specs wait on it.
  - Done when: a decision with no choice reports `open-decision` as a warning, and adding the choice clears it.
  - Needs: DECIDE-1
  - Follows: RULE-FIX-SUGGESTED

## Notes

Read from the discussion of 2026-12-10, where "design as discussion" was taken to mean decision records; confirm before building. Decisions would live in `intent/decisions/*.md`, one per file, with an `id: DEC-…` key, `## Question`, `## Options`, `## Choice` and `decided_by` and `date` keys. The goal, feature and spec rename (NAMING) becomes the first one. The format change goes into format-spec §2, §3 and §7 before it is built.
