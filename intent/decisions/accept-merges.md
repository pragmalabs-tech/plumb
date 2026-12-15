---
id: DEC-ACCEPT-MERGES
decided_by: hien
date: 2026-12-15
---

# Accept merges on this Mac, and never pushes

Who commits, who merges, and what stays with the owner.

## Question

RULE-LOCAL-WRITES says Plumb never commits. Agents that build on their own need somewhere to put their work, and accepting it has to mean something. What may Plumb write to git?

## Options

- **Agents commit on branches, Accept merges** Each build has its own branch and its own copy of the repo. Accept merges it into `main` on this Mac. Pushing stays with the owner.
- **Accept opens a pull request** The owner reviews again on GitHub. Needs a push, a network and a second review.
- **Plumb never commits** The owner commits and merges everything by hand.

## Choice

**Agents commit on branches, Accept merges.** Plumb never pushes. RULE-LOCAL-WRITES stays as it is until the runner is built, because it is still true of the app today; the specs for the runner change it.
