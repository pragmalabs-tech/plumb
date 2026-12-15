---
id: STAGES
goals: [STEER-BY-SPECS]
journey: lint
needs: [VISION]
milestone: M15
owner: hien
---

# Every feature has a stage, and the next one to build is known

A feature's stage is worked out from its files, and Plumb can say which feature should be built next and why.

## Purpose

The Board, the Master and the Builder all need the same answer to "where is this, and what is next?". If a person or an agent typed it, it would drift.

## Specs

- **STAGES-1** A feature can say which features must be done before it.
  - Done when: `needs: [CHECKOUT]` on a feature is a link in both directions in `plumb show`, a missing ID is a `broken-link`, and features that need each other in a circle give one error naming the circle.
  - Checked by: test features_need_features
  - Follows: RULE-FIX-SUGGESTED
- **STAGES-2** Plumb works out each feature's stage from its files: Idea, Discussion, Decided, Ready or Done.
  - Done when: a fixture with one feature in each stage gives that stage in `plumb graph --json` and `plumb show`; a built feature that gains a new spec goes back to Discussion; and a feature whose needs aren't done stays Decided.
  - Checked by: test stage_from_files
  - Follows: RULE-ONE-ENGINE, RULE-DETERMINISTIC
  - Needs: FORMAT-4, STAGES-1
- **STAGES-3** `plumb next` lists the Ready features in the order to build them, with the reason, then the waiting ones with what each waits for.
  - Done when: on a fixture, the order follows the missions, then how many features each unblocks, then the oldest agreement; each line gives its reason; and two runs give byte-identical output.
  - Checked by: test next_is_ordered
  - Follows: RULE-ONE-ENGINE, RULE-DETERMINISTIC
  - Needs: STAGES-2, VISION-2

## Notes

- The stage rules are in docs/factory.md. Executing, Checking and Accept, and the Master's hold, depend on a run, so they come with the runner in F2. Until then, Ready means agreed with every need done.
- A feature also waits for another feature's spec when one of its own specs `Needs` it.
- M15 is phase F1. The name keeps the milestone order, since F1 would sort before M1.
