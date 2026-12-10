---
id: GUIDE
goals: [FAST-LOOP, SELF-HOSTED]
journey: fix
milestone: M1
owner: hien
---

# Suggest a fix for every issue

Every issue Plumb finds, in any repo, comes with advice on how to fix it, and a ready prompt for Claude that keeps to the format's writing rules.

## Purpose

Finding a problem is half the loop. People new to the format don't know the safe way to fix a clash or a stale rule, and an agent without guidance may delete a spec or invent evidence. One written guide, used everywhere, makes every fix consistent and safe, and it works from the command line before the app exists.

## Specs

- **GUIDE-1** Every lint code has a written fix: what it means, the ways to fix it, the recommended one, what never to do, and a prompt.
  - Done when: the fix guide has a section for every lint code, and a test fails if a code has none.
  - Follows: RULE-FIX-SUGGESTED
  - Needs: LINT-15
- **GUIDE-2** `plumb lint` shows a one-line fix under each issue.
  - Done when: the clash in examples/shopfront is followed by "Change one of the two specs, or retire one, so that both can be true."
  - Follows: RULE-FIX-SUGGESTED, RULE-ONE-ENGINE
  - Needs: GUIDE-1, CLI-1
- **GUIDE-3** `plumb fix` prints a ready prompt for Claude for one issue, with the files involved.
  - Done when: `plumb fix intent/features/checkout.md:27` prints the clash prompt naming CHECKOUT-5 and REFERRAL-2, with checkout.md and referral-credit.md as files.
  - Follows: RULE-FIX-SUGGESTED, RULE-SAFE-FIX
  - Needs: GUIDE-1
- **GUIDE-4** Every suggested fix carries the writing rules, so Claude edits in place, retires rather than deletes, and never touches files outside intent.
  - Done when: every prompt in the guide ends with the shared rules block, checked by a test.
  - Follows: RULE-SAFE-FIX
  - Needs: GUIDE-1
- **GUIDE-5** After checking a rule against its changed source, one command records the new source hash.
  - Done when: `plumb rehash RULE-REFUND` in a copy of examples/shopfront writes a879d11, and the source-changed issue is gone.
  - Follows: RULE-SAFE-FIX
  - Needs: LINT-10
- **GUIDE-6** One command gives the next free number for a prefix, counting retired specs.
  - Done when: `plumb next-id ADDRESS` in examples/shopfront prints ADDRESS-3.
  - Needs: PARSE-1
- **GUIDE-7** The app's Fix with Claude uses the same prompts as the command line.
  - Done when: the Fix tab's prompt for the clash is the same text `plumb fix` prints, before the person edits it.
  - Follows: RULE-ONE-ENGINE, RULE-FIX-SUGGESTED
  - Needs: GUIDE-3, FIX-2
  - Milestone: M6

## Notes

The guide is [docs/fix-guide.md](../../docs/fix-guide.md). Changing it flags RULE-FIX-SUGGESTED for a recheck.
