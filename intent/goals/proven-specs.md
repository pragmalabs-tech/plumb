---
id: PROVEN-SPECS
metric: share of Plumb's built specs that name a check which passed (an automatic check green in CI on main, or a hand check redone since the last release)
target: 100% by 2027-03-31, with at most 10% hand checks
now: 0% (0 of 132 built specs name a check)
owner: hien
mission: MISSION-PROOF
---

# Every spec proves itself

A spec is true because a check says so, not because someone remembers testing it.

## Problem

Specs are only worth steering by if they are true. Today each Done when is a sentence: someone checks it once, by a test, a screenshot or by hand, and the ledger records that it was built on the builder's word. Nothing re-checks it later, so a spec can silently stop being true. Without a check behind every spec, the person reviewing specs still has to read code to trust them, and the whole approach falls back to code review.

## Notes

Measured by counting built specs with a `Checked by:` line whose check passed, once `plumb check` exists (Phase 1 of docs/roadmap.md). A check is a test, a command or a screenshot comparison, run in CI; or a hand check that names who checked and when, which goes stale at each release. A check that passes without proving its Done when counts as missing: each phase the owner spot-checks five random spec and check pairs.
