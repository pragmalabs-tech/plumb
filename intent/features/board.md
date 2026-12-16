---
id: BOARD
goals: [STEER-BY-SPECS, FAST-LOOP]
journey: read
milestone: M17
owner: hien
---

# See where every feature is

One column for each stage, so it is clear what moves, what is stuck and what needs you.

## Purpose

Project says how things fit together. The board says what is happening now.

## Specs

- **BOARD-1** The board has a column for each stage, Idea to Done, with its features and how many there are.
  - Done when: every feature and waiting idea is in exactly one column, the one `plumb show` gives; and a long column ends in "… more".
  - Checked by: test every_feature_has_one_column
  - Checked by: shot board
- **BOARD-2** A card says what happens now, or what it waits for, in a few words.
  - Done when: a build shows its step and time, a held feature the Master's reason, a feature in the way what it waits for, and a question or two failed checks show as "asks you".
  - Checked by: test cards_say_why
  - Checked by: shot board
  - Needs: BOARD-1, MASTER-1
- **BOARD-3** Cards move by themselves when the facts change, and can't be dragged.
  - Done when: a run that goes from Executing to Checking moves its card within a second with nothing pressed, and dragging a card does nothing.
  - Checked by: test cards_follow_the_run
  - Needs: BOARD-1
