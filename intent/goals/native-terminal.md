---
id: NATIVE-TERMINAL
metric: share of the 25 everyday terminal and Claude Code behaviours in docs/roadmap.md (Track T) that work as in a native macOS terminal, each with a check
target: 100% by 2027-02-28
now: 5 of 25 (2026-12-10)
owner: hien
---

# Claude Code feels at home in Plumb's terminal

The owner drives Claude Code from Plumb's terminal all day and never reaches for another terminal: keys, paste, links and sessions behave as in a native one, and every file Claude touches is one click away from review.

## Problem

In the new way of working the owner writes specs and Claude builds them in Plumb's terminal, so the terminal is where the work happens. Today it breaks the basics: Shift+Enter sends the message instead of starting a new line, input methods and Option-as-Meta don't work, a path Claude prints can't be opened unless it has a line number, and nothing says when Claude is waiting. Each gap sends the owner to another app, and once there, they stop reading the intent in Plumb.

## Notes

The 25 behaviours, with their state on 2026-12-10, are the Track T checklist in docs/roadmap.md. A behaviour counts when it has a check: a unit test for key bytes, a screenshot run, or a dated hand check. The checklist only grows when the owner adds to it.
