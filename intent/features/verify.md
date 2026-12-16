---
id: VERIFY
goals: [PROVEN-SPECS]
journey: lint
needs: [RUN]
milestone: M16
owner: hien
---

# Every spec is checked by someone who didn't build it

When a build is handed over, each spec's check is run and judged without the Builder's reasons, and only proof moves the feature on.

## Purpose

A builder that checks its own work finds what it meant, not what it did.

## Specs

- **VERIFY-1** `plumb check` runs the checks of a spec, a feature or the whole repo, and gives each spec its own result and proof.
  - Done when: on a fixture with a passing test, a failing command, a missing test and a `hand:` check, the four specs read passed, failed, failed (not found) and waits for a person.
  - Checked by: test each_spec_has_a_result
  - Follows: RULE-DETERMINISTIC
- **VERIFY-2** The Validator says whether each check really proves its `Done when`, from the spec and the code alone.
  - Done when: what the Validator is given holds the specs, the change and the results and none of the Builder's messages; and a check that passes but proves nothing fails its spec.
  - Checked by: test validator_never_sees_the_reasons
  - Needs: VERIFY-1, RUN-2
- **VERIFY-3** A failed check goes back to the Builder once; after a second failure it comes to the owner with the proof.
  - Done when: a stand-in that always fails is built twice and never a third time, and the feature then waits for the owner with both results.
  - Checked by: test no_third_try
  - Needs: VERIFY-2
- **VERIFY-4** A feature being built, being checked or waiting to be accepted shows that stage.
  - Done when: during one run `plumb show` on the feature gives Executing, then Checking, then Accept, and `plumb next` no longer lists it.
  - Checked by: test stages_follow_the_run
  - Needs: STAGES-2, VERIFY-1

## Not doing

- Running checks in CI and writing the ledger there (docs/roadmap.md, Phase 3).
