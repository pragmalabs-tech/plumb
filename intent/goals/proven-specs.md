---
id: PROVEN-SPECS
metric: share of Plumb's built specs whose Done when is checked by a named check that runs in CI
target: 100% by 2027-02-15
now: 0% (0 of 132 built specs name a check)
owner: hien
---

# Every spec proves itself

A spec is true because a check says so, not because someone remembers testing it.

## Problem

Specs are only worth steering by if they are true. Today each Done when is a sentence: someone checks it once, by a test, a screenshot or by hand, and the ledger records that it was built on the builder's word. Nothing re-checks it later, so a spec can silently stop being true. Without a check behind every spec, the person reviewing specs still has to read code to trust them, and the whole approach falls back to code review.

## Notes

Measured by counting built specs with a `Checked by:` line whose check ran green in the last CI run on main, once `plumb check` exists (Phase 1 of docs/roadmap.md). A check may be a test, a command, or a screenshot comparison; a hand check counts only when it names who checked and when.
