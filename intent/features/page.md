---
id: PAGE
goals: [STEER-BY-SPECS, PROVEN-SPECS]
journey: fix
milestone: M17
owner: hien
---

# One page to read, decide and follow a feature

Everything about a feature opens in one place, with only the choices that its stage has.

## Purpose

The owner decides what and why. This is where, from the first question to the last yes.

## Specs

- **PAGE-1** A card or a node opens the feature's page: why it exists, its specs as written, and what it needs and unlocks.
  - Done when: the page opens from Project, the board and ⌘P; each spec shows its `Done when` and how it is checked; and Source is one click away.
  - Checked by: shot page
  - Follows: RULE-READ-FIRST
- **PAGE-2** While an agent works, the page shows its steps and time, and you can stop it.
  - Done when: each step shows within a second, and Stop does what `plumb stop` does.
  - Checked by: test page_follows_the_run
  - Needs: PAGE-1, RUN-4
- **PAGE-3** When the Builder asks, you answer on the page.
  - Done when: the question and the suggestion show, one button takes the suggestion, any other answer can be typed, and the result is the same as `plumb answer`.
  - Checked by: test answer_from_the_page
  - Checked by: shot page-asks
  - Needs: PAGE-1, RUN-5
- **PAGE-4** In Accept, each spec shows its result, its proof and what the Validator said, and you accept or send it back.
  - Done when: Accept merges and Send back starts the Builder with your words, as the commands do; what only a person can check must be ticked before Accept can be pressed; and the change itself is one click away.
  - Checked by: test accept_from_the_page
  - Checked by: shot page-accept
  - Needs: PAGE-1, ACCEPT-1, ACCEPT-2
- **PAGE-5** A feature that failed twice, broke, or is held says why, with the way out beside it.
  - Done when: two failed checks show both results and Send back, a run that broke off shows Go on, and a held feature shows the Master's reason and Lift.
  - Checked by: test every_stop_has_a_way_out
  - Needs: PAGE-1, MASTER-1
- **PAGE-6** The page looks like the agreed design.
  - Done when: pictures of the page have the same parts and places as the `page-` pictures in `design/factory/`, with the colours and sizes of LOOK-2, and any difference is listed in `design/README.md` with its reason.
  - Checked by: shot page
  - Checked by: shot page-asks
  - Checked by: shot page-accept
  - Follows: RULE-QUIET-LOOK
  - Needs: PAGE-1, PAGE-3, PAGE-4
- **PAGE-7** You can start a ready feature from its page.
  - Done when: Build starts that feature as `plumb run FEATURE` does, also when another one is first in line; while one is being built or the agents are paused it can't be pressed, and it says why; and it isn't there for a feature that isn't ready.
  - Checked by: test build_from_the_page
  - Checked by: shot page-ready
  - Needs: PAGE-1, RUN-1
