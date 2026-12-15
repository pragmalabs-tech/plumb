---
id: FORMAT
goals: [FAST-LOOP]
journey: lint
milestone: M1.5
owner: hien
---

# Grow the format from use

The intent format learns from Plumb's own use: gaps found while writing Plumb's intent become proposals here, and the ones that are agreed become part of the format spec.

## Purpose

The format was designed before anyone used it. Plumb's own plan is its first real user. Each time the format can't say something we need, that is a gap every other repo will hit too.

## Specs

- **FORMAT-1** A feature or a single spec can say which milestone it ships in, and the milestones have an order.
  - Done when: `milestone:` on a feature and `Milestone:` on a spec are read, a spec's own value wins, and M1 sorts before M1.5, M2 and M10.
  - Follows: RULE-SAFE-FIX
- **FORMAT-2** Work done without pull requests, such as in a solo or local repo, can still prove a spec is built.
  - Done when: a ledger row `built` with `commit 1a2b3c4` passes when `built` allows `PR #N or commit SHA`, the format spec lists the form, and Plumb's own built specs have ledger rows with it.
  - Needs: FORMAT-1
- **FORMAT-3** A rule that no spec follows and no design applies is reported, the way a goal that nothing serves is.
  - Done when: `unfollowed-rule` is off by default, `[lint] unfollowed-rule = "warning"` in `intent.toml` turns it on, the fix guide has its section, and examples/shopfront still gives its 9 issues.
- **FORMAT-4** When the ledger has several rows for a spec, the last row is its status.
  - Done when: a spec with an `agreed` row followed by a `built` row is built, and in this repo PREVIEW-1 to 7, BRAND-3, BRAND-4 and READ-12 to 16 show as built.
  - Checked by: test last_ledger_row_wins
  - Follows: RULE-DETERMINISTIC
  - Milestone: M15

## Notes

Decided 2026-12-10: commits count as evidence for `built` (FORMAT-2), and `unfollowed-rule` is a warning that a repo turns on (FORMAT-3), with `[lint]` levels for every code.


Found by M1.5, the first pass of Plumb over its own intent:

- FORMAT-1: to check build order, the analysis had to hard-code which milestone each feature belongs to, and it found GUIDE-7 and SELF-4 needing specs from later milestones.
- FORMAT-2: the only evidence for built is `PR #N`. Plumb's M1 specs are built, but this repo has no pull requests yet, so the ledger can't say so.
- FORMAT-3: all of Plumb's rules are followed today, but nothing would say so if one stopped being followed.
- FORMAT-4: found on 2026-12-15. The first row wins today, so 14 built specs show as agreed. Both rows are kept, because STEER-1 needs the date of agreement.
