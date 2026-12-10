# Statuses

How far each what has got. Statuses are never typed by hand: they live in `status.md`, and each change needs evidence.

## Statuses

- **idea** Proposed, not agreed yet. A what with no row in the ledger is an idea.
- **agreed** Approved in a PR review.
  - Evidence: review PR #N
- **built** Code that makes it true is merged.
  - Evidence: PR #N or commit SHA (a merged PR, or a commit on main, whose `What: ID` trailer names it)
- **live** Deployed to customers.
  - Evidence: deploy #N (a GitHub deployment that includes the built PR)
- **retired** No longer true on purpose. Moved to `## Retired` in its file.
  - Evidence: PR #N

## Order

idea → agreed → built → live. Skipping a step is allowed only with evidence for the later step.
