---
id: SHAPE
goals: [STEER-BY-SPECS]
journey: fix
milestone: M17
owner: hien
---

# Discuss an idea until it is decided

You say what and why in your own words; the Shaper writes the specs, asks, and shows what changed.

## Purpose

Today this happens in a terminal. It is the longest part of the owner's work, so it has to be the easiest.

## Specs

- **SHAPE-1** Discussing an idea turns it into a feature with specs, and you talk to the Shaper on its page.
  - Done when: after one message a feature file exists that names a goal and a check for each spec, lint has no new errors, the idea says what it became, and nothing outside `intent/` changed.
  - Checked by: test idea_becomes_specs
  - Decided by: DEC-CLAUDE-CLI
  - Needs: INBOX-2, RUN-7
- **SHAPE-2** The Shaper asks one question at a time, with a recommendation, and only about what and why.
  - Done when: a question shows its choices with the recommended one marked, a choice is one click, and your own words can always be typed instead.
  - Checked by: test questions_have_a_recommendation
  - Checked by: shot page-discuss
  - Needs: SHAPE-1
- **SHAPE-3** Each change to a spec since you last looked shows before, now and why.
  - Done when: after the Shaper changes one spec of three, only that one is marked, with both texts and the reason.
  - Checked by: test changes_since_you_looked
  - Needs: SHAPE-1, STEER-2
- **SHAPE-4** Agree records every spec as agreed, and Drop keeps the idea with your reason.
  - Done when: Agree commits the feature and one `agreed` row for each spec on `main`, and can't be pressed while lint has an error in it; Drop writes your reason in the idea's file.
  - Checked by: test agree_and_drop
  - Needs: SHAPE-1
- **SHAPE-5** Before you reopen something already built, you see what depends on it.
  - Done when: reopening lists each feature that needs it and each spec linked to its specs, and what is merged stays as it is until you accept the new version.
  - Checked by: test reopening_shows_what_depends
  - Needs: SHAPE-4
