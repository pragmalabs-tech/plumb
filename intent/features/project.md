---
id: PROJECT
goals: [FAST-LOOP, STEER-BY-SPECS]
journey: read
milestone: M17
owner: hien
---

# See the whole project as one graph

One picture from the vision down to every feature, each with its ID and status, and what waits for what.

## Purpose

The owner said it: without this they can't understand the whole project. It replaces Tree.

## Specs

- **PROJECT-1** Project shows the vision, its missions in order, their goals and the features that serve them, each with its ID, name and stage.
  - Done when: examples/shopfront shows its vision, every mission, goal and feature once under the first goal it serves, and each feature's stage is the one `plumb show` gives.
  - Checked by: test project_matches_the_model
  - Checked by: shot project
  - Follows: RULE-QUIET-LOOK, RULE-ONE-ENGINE
- **PROJECT-2** Colour says whose turn it is: yours, an agent's, waiting, or done.
  - Done when: Discussion and Accept, and anything that asks you, have the "yours" colour; Ready, Executing and Checking have the agents'; and the stage is also written, so colour is never the only sign.
  - Checked by: test colour_is_whose_turn
  - Checked by: shot project
  - Needs: PROJECT-1
- **PROJECT-3** Choosing a feature shows what it needs and what it unlocks.
  - Done when: with a feature chosen, lines go to each feature it needs and from each one that needs it, and no other lines show.
  - Checked by: shot project-needs
  - Needs: PROJECT-1
- **PROJECT-4** A goal with many features shows the ones that matter now, then "… more", which opens a list to search and filter by stage.
  - Done when: a goal with 20 features shows at most 6, yours first and done last, and "14 more" opens the list with all 20.
  - Checked by: test long_lists_are_shortened
  - Checked by: shot project-more
  - Needs: PROJECT-1
- **PROJECT-5** The graph can be moved, zoomed and walked with the arrow keys, and stays fast with 500 features.
  - Done when: with 500 features it opens and moves inside the budgets in architecture §5, and every node can be reached and opened without the mouse.
  - Checked by: test project_stays_fast
  - Follows: RULE-BUDGETS
  - Needs: PROJECT-4
- **PROJECT-6** You can put the missions in another order, and the next pick follows it.
  - Done when: moving the second mission up changes only the order in `intent/vision.md`, `plumb next` follows it, and a build that is running isn't stopped.
  - Checked by: test missions_can_be_reordered
  - Needs: PROJECT-1

## Notes

When this is built, TREE is retired: Project shows all that it did except each spec, which is on the feature's page.
