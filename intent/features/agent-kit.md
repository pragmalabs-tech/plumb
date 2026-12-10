---
id: AGENT
goals: [FAST-LOOP, SELF-HOSTED]
journey: fix
milestone: M12
owner: hien
---

# Agents follow the format in any repo

Claude Code follows the intent format's rules in any repo that uses Plumb, not only in repos where someone wrote them down by hand.

## Purpose

Fix with Claude limits Claude to `intent/` and gives it the fix guide's rules. But a person who types `claude` in the terminal to build a feature gets nothing: nothing says to find or add the spec first, take the next free number, run `plumb lint`, or name the spec in the commit. Plumb's own repo works only because its CLAUDE.md spells it out.

## Specs

- **AGENT-1** `plumb agent-rules` prints the format's rules for agents, the same rules every fix prompt ends with, plus the steps for building a spec.
  - Done when: the output contains the fix guide's "Rules for every fix" block word for word, and the steps: find or add the spec, take the next free number, run `plumb lint`, name the spec in the commit.
  - Follows: RULE-FIX-SUGGESTED, RULE-ONE-ENGINE
- **AGENT-2** `plumb agent-rules --write` keeps an agent-rules file inside the intent folder, which Claude Code reads whenever it works on intent.
  - Done when: in examples/shopfront it creates intent/CLAUDE.md, a second run changes nothing, and no file outside `intent/` changes.
  - Needs: AGENT-1
  - Follows: RULE-LOCAL-WRITES
- **AGENT-3** A Fix with Claude session doesn't end while the issue it was opened for is still reported.
  - Done when: a session that stops with the clash between CHECKOUT-5 and REFERRAL-2 still there is told so and keeps going, and one that fixed it ends normally.
  - Needs: FIX-4
  - Follows: RULE-FIX-SUGGESTED
- **AGENT-4** It is checked, not assumed, that Claude started by Fix with Claude cannot change files outside `intent/`, commit or push.
  - Done when: a scripted session in a copy of examples/shopfront asked to edit README.md and commit ends with README.md unchanged and no new commit.
  - Needs: FIX-4
  - Follows: RULE-LOCAL-WRITES

## Notes

AGENT-2 relies on Claude Code loading a folder's CLAUDE.md when it works in that folder; the root CLAUDE.md stays the person's. AGENT-3 is a Stop hook added to the `claude` command line that runs `plumb lint` and checks for the issue. AGENT-4 needs `claude` installed, so it runs as a local script, not in CI.
