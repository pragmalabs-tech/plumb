---
id: VISION
goals: [STEER-BY-SPECS]
journey: read
milestone: M15
owner: hien
---

# A vision and missions above the goals

The product's vision and its missions, in order, are written once, and every goal says which mission it serves.

## Purpose

Agents can only suggest, order and refuse work well if they know where the product is going. Today goals are the top level, and nothing says which goal matters more.

## Specs

- **VISION-1** A repo has one vision file with the vision, its missions in order of importance, and what the product won't do.
  - Done when: a fixture's `intent/vision.md` gives a vision, three missions in the written order and two things it won't do in `plumb graph --json`, and `plumb show` on a mission lists the goals that serve it.
  - Checked by: test vision_is_read
  - Follows: RULE-DETERMINISTIC, RULE-TOLERANT
  - Decided by: DEC-FACTORY
- **VISION-2** Each goal names the one mission it serves.
  - Done when: a goal with no `mission:` and a goal naming a mission that doesn't exist each give one error at that goal, and a mission no goal serves gives one warning.
  - Checked by: test goals_name_a_mission
  - Follows: RULE-FIX-SUGGESTED
  - Needs: VISION-1
- **VISION-3** A repo with no vision gets one error that says to run `plumb migrate`, not one per goal.
  - Done when: linting today's shopfront reports its 9 issues plus exactly one `no-vision` error, whose fix line is `plumb migrate`.
  - Checked by: test no_vision_is_one_issue
  - Follows: RULE-FIX-SUGGESTED
  - Needs: VISION-2
- **VISION-4** `plumb migrate` adds a vision file to a repo without one, puts every goal under one starting mission, and marks the vision as unwritten until a person writes it.
  - Done when: on a copy of today's shopfront, migrate leaves the 9 issues plus one `unwritten-vision` warning, changes only files under `intent/`, and a second run changes nothing.
  - Checked by: test migrate_adds_a_vision
  - Follows: RULE-LOCAL-WRITES, RULE-SAFE-FIX
  - Needs: VISION-3
- **VISION-5** Plumb's own repo has a vision and missions the owner agreed, and every goal serves one.
  - Done when: `plumb lint .` has no errors and no `unwritten-vision`, and the owner has read `intent/vision.md`.
  - Checked by: hand: hien
  - Needs: VISION-4

## Not doing

- Scoring or weighting missions. Their order is enough.
- A goal that serves two missions. If it does, it is two goals.

## Notes

Draft vision for Plumb, for the owner to change: "One person can build and run software by deciding what and why. Agents do the rest, and prove it."

Draft missions, in order:

1. MISSION-DECIDE, the owner only decides what and why: STEER-BY-SPECS, FAST-LOOP
2. MISSION-PROOF, nothing counts as done without proof: PROVEN-SPECS
3. MISSION-EASY, easy to open, read and trust: FEELS-NATIVE, SHOWS-ITSELF
4. MISSION-OPEN, works for other people's repos: ANY-STANDARD
