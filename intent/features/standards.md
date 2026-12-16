---
id: STANDARD
goals: [ANY-STANDARD]
journey: open
owner: hien
---

# Pick the spec standard a repo already follows

A repo chooses how its specs are written, in Plumb's own way or a published one, and Plumb still reads it into the same goals, features, specs, checks and status.

## Purpose

Teams already write specs in a method of their own or a published one. Asking them to rewrite everything first means most never start. A standard changes the words and the shape but maps onto the one core model, so the tree, lint and ledger keep working.

## Specs

- **STANDARD-1** A repo that names no standard reads exactly as it does today, under the Plumb standard.
  - Done when: examples/shopfront and this repo give byte-identical `plumb lint --json` and `plumb graph --json` with no `standard` line and with `standard = "plumb"` in intent.toml.
  - Follows: RULE-DETERMINISTIC
- **STANDARD-2** A repo picks its standard with `standard = "…"` in intent.toml. The standard sets the words, required fields, lint rules, templates and folder layout, and nothing else.
  - Done when: an unknown name reports an issue at that line of intent.toml, and the format spec lists what a standard may change and that it can't add a concept.
  - Needs: STANDARD-1
- **STANDARD-3** A repo written in one widely used standard opens with a correct tree and lint. Every core concept it has is read, and the rest is kept as prose.
  - Done when: a fixture repo in that standard lints with no errors, and its graph matches a reviewed snapshot.
  - Needs: STANDARD-2
- **STANDARD-4** Opening a repo that already has specs in another format, and names no standard, suggests one, previews what becomes a goal, feature, spec or check and what is missing, and applies it on a branch, writing only under `intent/`.
  - Done when: on a copy of the STANDARD-3 fixture with intent.toml removed, Plumb suggests that standard, and applying it changes only files under `intent/`, on a new branch.
  - Follows: RULE-LOCAL-WRITES
  - Needs: STANDARD-3

## Notes

Phase 4 of docs/roadmap.md. Which imported standard comes first (GitHub Spec Kit or Kiro's requirements) is still open decision 6 there, so STANDARD-3 doesn't name one yet. STANDARD-1 and STANDARD-2 make Plumb's own format the first standard, and STANDARD-3 adds the second.
