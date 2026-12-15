---
id: STEER-BY-SPECS
metric: share of specs built each month that were agreed by a person before their build commit
target: 100% from 2027-01-01
now: 0% (0 of 132 built specs were ever agreed; specs go from idea to built)
owner: hien
mission: MISSION-DECIDE
---

# Steer the product by its specs

The person who owns the product decides what gets built by writing and agreeing specs, and reviews changes by reading what changed in the specs, not the code.

## Problem

When the builder (a person or Claude) writes the spec and builds it in one go, the spec describes what was built instead of what was wanted, and the owner learns what the product does only by reading code. The owner needs one gate before building (agree the spec) and one view after (what changed in the intent between two versions), so the specs stay the owner's plan.

## Notes

Measured from the ledger and git: for each spec that turned built in the month, an `agreed` row whose evidence is older than the commit that built it. The practice starts in Phase 0 with no new tools: the owner adds the `agreed` row when handing a spec over. Phase 2 adds the lint and `plumb diff A..B`, the review view.
