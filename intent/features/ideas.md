---
id: IDEAS
goals: [FAST-LOOP]
journey: fix
milestone: M14
owner: hien
---

# Ask Claude for ideas toward a goal

On any goal, the person can ask Claude what to do next. Claude reads the goal, what is built and what is open, and proposes a few new specs as ideas, on a branch, for the person to accept or drop in review.

## Purpose

Goals say where the product should go: a metric, a target and where it is now. Specs say what is planned. Nobody checks the gap between them: a goal can sit behind its target while every spec under it is built, and no one writes the next one. Claude can read the whole intent at once and propose the next steps, but only if it gets a clear brief and safe limits. Plumb already has both: a deterministic engine and Fix with Claude's branch and intent-only rules.

## Specs

- **IDEAS-1** `plumb brief GOAL` prints one page about a goal: its metric, target and now, each of its features with its specs by status, and its open issues.
  - Done when: `plumb brief GROW-ORDERS` in examples/shopfront lists "paid orders per week · +9% → +15% by 2027-03-31", the features Checkout and Referral credit with each spec's status, and the clash between CHECKOUT-5 and REFERRAL-2; running it twice gives byte-identical output.
  - Follows: RULE-ONE-ENGINE, RULE-DETERMINISTIC
  - Needs: CLI-1
- **IDEAS-2** `plumb brief GOAL --prompt` prints a prompt for Claude: the brief, then a request for at most three new specs as ideas, each with a `Done when`, none repeating an existing spec, plus any decision that needs a person, written as an open question.
  - Done when: the prompt for GROW-ORDERS contains the brief, asks for at most three ideas, and ends with the fix guide's shared rules block, checked by a test.
  - Follows: RULE-SAFE-FIX, RULE-FIX-SUGGESTED
  - Needs: IDEAS-1, GUIDE-4
- **IDEAS-3** **Ask Claude for ideas** on a goal in the Tree view's Selected tab opens a terminal tab on the branch `intent/ideas-<goal>` and runs `claude` with that prompt, allowed to edit only `intent/` and never to commit or push.
  - Done when: on a copy of examples/shopfront, the button on GROW-ORDERS opens a terminal tab on `intent/ideas-grow-orders`, and the command it runs has the same `--allowedTools` and `--disallowedTools` as Fix with Claude.
  - Follows: RULE-LOCAL-WRITES, RULE-REAL-SHELL, RULE-ONE-RESULT, RULE-SAME-LOOK
  - Needs: IDEAS-2, TREE-3, FIX-3

## Not doing

- Running on its own. Plumb never starts an agent the person didn't ask for. A weekly run belongs in a scheduled task or a GitHub Action that opens a PR, outside the app, using `plumb brief --prompt`.
- Code changes. Claude proposes intent; building it is a separate step the person starts.
- A vision file. Goals already carry the direction, with a metric. If a product needs a vision above its goals, that is a format change for format-spec first.

## Notes

Changed 2026-12-15 by #DEC-FACTORY: agents may start on their own inside set limits, and a vision sits above the goals. The first and third points under Not doing describe this feature as it was built, not the factory.

New specs land as ideas: a spec with no ledger row is an idea (`_foundation/statuses.md`), so they show as `idea` in Tree and lint checks them like any other spec. The person accepts them by merging the branch and drops them by deleting it.

The limit of three per run keeps review short. The brief comes from the engine, not from Claude reading files, so Claude and the person look at the same picture.
