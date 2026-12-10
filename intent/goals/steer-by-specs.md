---
id: STEER-BY-SPECS
metric: share of specs built each month that were agreed by a person before their build commit
target: 100% from 2027-03-15
now: 0% (0 of 132 built specs were ever agreed; specs go from idea to built)
owner: hien
---

# Steer the product by its specs

The person who owns the product decides what gets built by writing and agreeing specs, and reviews changes by reading what changed in the specs, not the code.

## Problem

When the builder (a person or Claude) writes the spec and builds it in one go, the spec describes what was built instead of what was wanted, and the owner learns what the product does only by reading code. The owner needs one gate before building (agree the spec) and one view after (what changed in the intent between two versions), so the specs stay the owner's plan.

## Notes

Measured from the ledger and git: for each spec that turned built in the month, an `agreed` row whose evidence is older than the commit that built it. `plumb diff A..B` is the review view (Phase 2 of docs/roadmap.md).
