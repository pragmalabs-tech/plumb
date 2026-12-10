---
id: FORMAT
why: [SELF-HOSTED, FAST-LOOP]
journey: lint
milestone: M1.5
owner: hien
---

# Grow the format from use

The intent format learns from Plumb's own use: gaps found while writing Plumb's intent become proposals here, and the ones that are agreed become part of the format spec.

## Why

The format was designed before anyone used it. Plumb's own plan is its first real user. Each time the format can't say something we need, that is a gap every other repo will hit too.

## What

- **FORMAT-1** A feature or a single what can say which milestone it ships in, and the milestones have an order.
  - Done when: `milestone:` on a feature and `Milestone:` on a what are read, a what's own value wins, and M1 sorts before M1.5, M2 and M10.
  - Follows: RULE-SAFE-FIX
- **FORMAT-2** Work done without pull requests, such as in a solo or local repo, can still prove a what is built.
  - Done when: the team agrees an evidence form for it (for example `commit <hash>`), the format spec lists it, and Plumb's own M1 whats get ledger rows with it.
  - Needs: FORMAT-1
- **FORMAT-3** A rule that no what follows and no design applies is reported, the way a why that nothing serves is.
  - Done when: the team agrees the code and its severity, the fix guide has its section, and a rule with no followers in a test repo is reported.

## Notes

Found by M1.5, the first pass of Plumb over its own intent:

- FORMAT-1: to check build order, the analysis had to hard-code which milestone each feature belongs to, and it found GUIDE-7 and SELF-4 needing whats from later milestones.
- FORMAT-2: the only evidence for built is `PR #N`. Plumb's M1 whats are built, but this repo has no pull requests yet, so the ledger can't say so.
- FORMAT-3: all of Plumb's rules are followed today, but nothing would say so if one stopped being followed.
