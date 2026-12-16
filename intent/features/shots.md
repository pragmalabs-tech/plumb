---
id: SHOTS
goals: [PROVEN-SPECS]
journey: lint
milestone: M17
owner: hien
---

# A screenshot can prove a spec

A check can be a picture of the running app, and the Validator looks at it.

## Purpose

Most of what comes next is on screen. Without this, only a person could check it, and every screen would wait for the owner.

## Specs

- **SHOTS-1** `plumb check` takes the picture a spec names from the running app, and the same steps give the same screen every time.
  - Done when: a spec with `Checked by: shot NAME` opens the app on the steps saved under that name and saves the picture; a name with no steps is "not found"; and the owner's own open tabs and layout are as they were.
  - Checked by: test a_shot_is_taken
  - Needs: VERIFY-1
- **SHOTS-2** The Validator is given the picture and says whether it shows what the `Done when` says.
  - Done when: the picture is among what the Validator is given, and one that shows something else fails its spec.
  - Checked by: test validator_sees_the_picture
  - Needs: SHOTS-1, VERIFY-2
