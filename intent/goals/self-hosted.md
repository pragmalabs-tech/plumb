---
id: SELF-HOSTED
metric: share of Plumb's built specs whose ledger row cites a merged PR and was written by CI, not by hand
target: 100% of specs built after 2027-04-15
now: 0% (132 specs built, every row written by hand with a commit as evidence; M1–M6 is 84 of 86 built)
owner: hien
---

# Plumb is built with Plumb

Plumb's own plan lives in its own format, and Plumb checks it on every change.

## Problem

A tool for keeping intent honest has to prove it on itself first. If Plumb's own plan drifts from what it builds, the format or the tool is wrong, and the team should find out first.

While the builder writes the ledger by hand, the ledger is only as honest as the builder. It already drifted once: RELEASE-1, RELEASE-2 and RELEASE-4 were built but stayed ideas. The ledger has to be written by the same CI run that proves the checks.

## Notes

The first metric (M1–M6 specs built) is met in all but name: 84 of 86. On 2026-12-10 the metric moved to who writes the ledger (Phase 3 of docs/roadmap.md).
