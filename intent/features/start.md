---
id: START
goals: [EASY-START]
journey: open
milestone: M19
owner: hien
needs: [SHAPE, DESK]
---

# Open an existing project and set it up

Plumb maps what the project already does, and you say why. Detail comes later, only where something changes.

## Purpose

Writing every spec of an existing product first would give hundreds to review, many of them guesses. A map is enough to start, and the rest is written when it is needed.

## Specs

- **START-1** A folder without Plumb's files shows what Plumb found in it and one button, Set up with Plumb.
  - Done when: it names the main branch, how the tests are run, the README, the documents and any `CLAUDE.md`; it says what is missing, such as git; and before the button is pressed no agent has run and no file has changed.
  - Checked by: test a_plain_folder_is_understood
  - Checked by: shot start-found
- **START-2** An agent reads the project without changing it, and drafts the vision, missions, goals and features.
  - Done when: it works in a copy that has only what is committed, so files that git ignores aren't in it; it has only tools that read; your folder is unchanged; and each feature names the files it was found in.
  - Checked by: test the_reader_changes_nothing
  - Needs: START-1
- **START-3** Four questions, each with the agent's guess, turn guesses into what you mean.
  - Done when: each guess is marked as a guess until you confirm or correct it, one click takes it, and Agree can't be pressed while the vision, a mission or a goal is still a guess.
  - Checked by: test guesses_need_a_yes
  - Checked by: shot start-questions
  - Needs: START-2
- **START-4** You see the features it found on the graph, and correct them before anything is saved.
  - Done when: you can rename, join and remove features, and what looks half finished is in Discussion with the reason.
  - Checked by: test the_map_can_be_corrected
  - Checked by: shot start-map
  - Needs: START-2
- **START-5** What works but has no test says "works, not proven", here and in every other project.
  - Done when: each feature it found has one spec in one line; a spec that is built and has no check says "works, not proven" on Project, on its page and in `plumb show`; and it says "proven" only after a check has passed.
  - Checked by: test built_is_not_proven
  - Needs: START-2
- **START-6** Agree saves it all as one commit that you can undo.
  - Done when: the commit on `main` adds only `intent/` and `intent.toml`, `plumb lint` has no errors, existing documents are linked and not moved, removing those two gives the project back as it was, and nothing is pushed.
  - Checked by: test setting_up_is_one_commit
  - Follows: RULE-LOCAL-WRITES
  - Needs: START-3, START-4
- **START-7** The project's own tests run once before the first build.
  - Done when: tests that already fail are listed for you before any build, and a later build isn't failed for them.
  - Checked by: test old_failures_are_known
  - Needs: START-6
- **START-8** Before a mapped feature is changed for the first time, how it works today is written down and proven.
  - Done when: an idea that touches such a feature adds specs for what it does today, each with a test that passes before the change and after it, and you see them before you agree the change.
  - Checked by: test today_is_written_down_first
  - Needs: START-6, SHAPE-1

## Not doing

- Teams that merge by pull request: Accept merges into `main` on your Mac.
- Reading GitHub issues or Jira.
- Several products in one repo. You choose one folder.
- A new, empty project. It gets the same four questions later.

## Notes

`intent.toml` is outside `intent/`, so RULE-LOCAL-WRITES has to allow it for START-6, once, when the owner agrees the map.

STANDARD-4 also suggests a setup when a repo is opened. If START is agreed, STANDARD-4 is only for repos that already have specs in another standard.
