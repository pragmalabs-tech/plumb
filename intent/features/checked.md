---
id: CHECKED
goals: [PROVEN-SPECS, STEER-BY-SPECS]
journey: lint
milestone: M15
owner: hien
---

# Every agreed spec says how it is checked

A spec names the check that will prove it before anyone builds it.

## Purpose

The agent that checks work needs to know what to run, and it must be settled before the build, so the builder can't choose an easy check afterwards.

## Specs

- **CHECKED-1** A spec names its check with `Checked by:`, as a test, a command, a screenshot, or a person.
  - Done when: `test NAME`, `command LINE`, `shot NAME` and `hand: WHO` are each read and shown by `plumb show`, and any other form gives one error at that line.
  - Checked by: test checked_by_is_read
  - Follows: RULE-DETERMINISTIC, RULE-FIX-SUGGESTED
- **CHECKED-2** A spec that is agreed but names no check is an error, so it can't be built.
  - Done when: an `agreed` spec with no `Checked by:` gives one `no-check` error; the same spec as an idea or already built gives none.
  - Checked by: test agreed_needs_a_check
  - Follows: RULE-FIX-SUGGESTED
  - Needs: CHECKED-1, FORMAT-4
- **CHECKED-3** `plumb plan` counts the built specs that name no check, so the old ones aren't forgotten.
  - Done when: a fixture with three built specs, one naming a check, prints "2 built specs name no check".
  - Checked by: test plan_counts_unchecked
  - Needs: CHECKED-1

## Not doing

- Running the checks. That is the runner, in phase F2.
- Naming checks for the specs already built. They are done in batches later (docs/roadmap.md, Phase 1).

## Notes

A spec may have several `Checked by:` lines; all of them must pass. BRAND-1, 2, 5, 6 and 7 and PREVIEW-8 were agreed before this and got their checks named with CHECKED-2.
