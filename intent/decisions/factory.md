---
id: DEC-FACTORY
decided_by: hien
date: 2026-12-15
---

# Plumb becomes a factory for specs

What Plumb is for, who writes the specs, and whether agents start on their own.

## Question

Plumb shows and checks specs, and the owner writes them and starts every Claude session by hand. The owner wants to put in an idea, discuss it, then wait. Should Plumb run the work itself?

## Options

- **A factory** Agents draft specs, build and check. The owner decides what and why, agrees the specs, and accepts the result.
- **Stay a viewer** The owner keeps writing specs and starting Claude by hand. Nothing breaks, and the owner stays the bottleneck for how as well as what.

## Choice

**A factory**, as described in [the factory page](../../docs/factory.md). This overturns three earlier choices: Plumb may start agents without being asked each time, inside the limits on that page; a vision sits above the goals; and agents draft the specs while the owner agrees them. No spec is built before the owner agrees it.

Until the runner exists, Claude drafts and builds from the terminal under the same rule.
