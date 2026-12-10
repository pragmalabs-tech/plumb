---
id: DEC-NAMES
decided_by: hien
date: 2026-12-10
---

# Names for the three levels of intent

The words Plumb and the format use for the business idea, the group of specs, and the product spec.

## Question

The v0.1 format called the business idea a "why" and the product spec a "what". Which names should the levels have, and should the new names reach the file format or stay in the app?

## Options

- **Goal · Feature · Spec** Short, and fits the tree boxes and the status bar: "3 goals · 19 features · 123 specs".
- **Business idea · Feature · Spec** The words used in the discussion. Longer, so labels get cramped in the tree and the status bar.
- **Objective · Feature · Requirement** Classic product-management names.

Separately: apply the names to the UI words only, so repos keep `why/` and `what/` and need no migration, or to the UI and the file format, which breaks v0.1 repos and needs `plumb migrate`.

## Choice

**Goal · Feature · Spec**, in the UI and the file format. The format becomes v0.2 and `plumb migrate` moves a v0.1 repo (format-spec §11.22).
