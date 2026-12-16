---
id: ACCEPT
goals: [STEER-BY-SPECS, PROVEN-SPECS]
journey: fix
needs: [VERIFY]
milestone: M16
owner: hien
---

# The owner accepts the result, and only then is it merged

The owner sees each spec with its proof, then accepts it or says what is different from what they wanted.

## Purpose

This is the owner's second and last fixed moment. It has to be quick, and nothing may reach `main` without it.

## Specs

- **ACCEPT-1** `plumb accept` shows each spec with its proof, merges the branch into `main` on this Mac, and records every spec as built by that merge.
  - Done when: after accepting, `main` has the merge, each spec's `built` row names that commit, the copy is removed and nothing was pushed; a feature that isn't in Accept, or uncommitted changes the merge would touch, is refused.
  - Checked by: test accept_merges_and_records
  - Decided by: DEC-ACCEPT-MERGES
- **ACCEPT-2** `plumb send-back` returns the feature to the Builder with the owner's words, unchanged.
  - Done when: the words reach the next build exactly as typed, they are kept with the feature's runs, and the feature is back in Executing.
  - Checked by: test words_arrive_unchanged
  - Needs: ACCEPT-1
