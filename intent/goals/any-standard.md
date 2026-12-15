---
id: ANY-STANDARD
metric: spec standards a repo can choose that map onto Plumb's core model, each proven by a fixture repo (every core concept the standard has is read, and the rest is kept as prose)
target: 2 by 2027-06-30 (Plumb's own and one widely used standard)
now: 0 (Plumb's format exists, but it isn't written as a standard apart from the core)
owner: hien
mission: MISSION-OPEN
---

# Any spec-driven repo opens in Plumb

A team keeps writing specs the way they already do, picks that standard in Plumb, and still gets the linked tree, lint, validation and status.

## Problem

Teams that work from specs already follow a method: their own, or a published one such as GitHub Spec Kit, Kiro's requirements, or BDD scenarios. If Plumb only reads its own format, each team must rewrite everything before Plumb helps, and most won't. But if every method is read loosely, the parser can't link goals, features, specs, checks and status into one model, and Plumb loses what makes it useful.

## Notes

The core model is fixed: goal, feature, spec, validation, status with evidence, and links. A standard may change words, required fields, sentence shape, lint rules, templates and folder layout. It never adds a concept the core lacks; a new concept goes into the format spec first. When a repo opens, Plumb detects what is there, suggests a standard with the fixes, previews the mapping and applies it on a branch, writing only under intent/ (Phase 4 of docs/roadmap.md).
