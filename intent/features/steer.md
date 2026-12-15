---
id: STEER
goals: [STEER-BY-SPECS]
journey: lint
owner: hien
---

# The owner agrees specs before they are built, and reviews the change in specs

The owner steers the product at two moments: agreeing a spec before anyone builds it, and reading what changed in the intent after, before any code.

## Purpose

When the builder writes a spec and builds it in one go, the spec describes what was built, not what was wanted. A gate before building and a view of the intent after keep the specs the owner's plan.

## Specs

- **STEER-1** A commit whose `Spec:` trailer names a spec with no `agreed` row older than that commit is reported by lint.
  - Done when: in a fixture repo, a commit naming a spec with no `agreed` row gives one warning at the trailer's spec, and adding an `agreed` row dated before the commit clears it.
  - Follows: RULE-DETERMINISTIC
- **STEER-2** `plumb diff A..B` lists the specs added, changed and retired, the status moves, and the new decisions and notes between two refs.
  - Done when: on this repo, the diff between two tagged versions matches a reviewed golden file, and the same refs always give byte-identical output.
  - Checked by: test diff_matches_golden
  - Follows: RULE-DETERMINISTIC, RULE-ONE-ENGINE
- **STEER-3** The app shows a What changed view of the same diff, for the owner to read on a pull request before the code diff.
  - Done when: the view for two refs lists exactly the entries of `plumb diff` for those refs, in the same order.
  - Follows: RULE-ONE-ENGINE, RULE-QUIET-LOOK
  - Needs: STEER-2
- **STEER-4** One command reviews new specs before building: lint, plus clashes, a `Done when` that can't be checked, and the wrong feature or goal, as a short report.
  - Done when: on a fixture with one spec of each kind of problem, the report names each of them once, and a clean spec gets no entry.
  - Follows: RULE-FIX-SUGGESTED

## Notes

Phase 2 of docs/roadmap.md. The practice starts in Phase 0 by hand: the owner adds the `agreed` row when handing a spec over. These specs give it tools.
