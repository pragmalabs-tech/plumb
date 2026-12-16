---
id: DESK
goals: [STEER-BY-SPECS, FAST-LOOP]
journey: open
milestone: M17
owner: hien
---

# Put in an idea, then wait

From anywhere you can add an idea, see what needs you, and pause it all; the rest goes on by itself.

## Purpose

This is what makes it a factory: the next feature starts without being told to.

## Specs

- **DESK-1** Add idea saves one line in your own words from any screen.
  - Done when: ⌘N, a line and Enter writes the idea's file before any agent runs, and it is on the board.
  - Checked by: test add_an_idea
  - Needs: INBOX-1
- **DESK-2** Plumb always shows how many things need you, and takes you to the next one.
  - Done when: the count is the discussions, questions, failed checks and results that wait for you; pressing it opens the one that blocks the most; and it goes down when you decide.
  - Checked by: test needs_you_is_counted
- **DESK-3** When it is on, the next ready feature starts by itself while Plumb is open.
  - Done when: after a feature reaches Accept the next one in `plumb next` starts with nothing pressed; it is off until you turn it on for a repo; and only one is built at a time.
  - Checked by: test next_starts_by_itself
  - Needs: RUN-1, MASTER-1
- **DESK-4** Pause stops anything new from starting, and lets what runs finish its step or stops it, as you choose.
  - Done when: while paused nothing starts, quitting Plumb loses no work, and Resume goes on from there.
  - Checked by: test pause_loses_nothing
  - Needs: DESK-3, RUN-6
- **DESK-5** After time away, one page says what finished, what moves and what waits for you.
  - Done when: it lists only what changed since Plumb was last in front, each line opens its feature, and it doesn't show when nothing changed.
  - Checked by: test since_you_left
  - Checked by: shot since-you-left
- **DESK-6** The views are Project, Board and Agents, and the terminal is hidden until you ask for it.
  - Done when: a repo opens on Project; Tree, Issues and Designs are no longer views, an issue shows on its feature's page, and files, Source and a design are one click from there; the terminal opens from the menu and from "Open session in terminal".
  - Checked by: shot views
  - Decided by: DEC-TERMINAL-HIDDEN
  - Needs: PROJECT-1, BOARD-1, PAGE-1, AGENTS-1
- **DESK-7** Every issue is one click away, also those that belong to no feature.
  - Done when: the count of issues stays at the bottom of every screen; pressing it opens the whole list beside the screen you are on; each issue opens its place; and on examples/shopfront all 9 are in the list.
  - Checked by: test every_issue_is_listed
  - Checked by: shot issue-list
  - Needs: DESK-6
- **DESK-8** The Master looks again at a feature it holds when something it may have waited for is done.
  - Done when: after PROJECT is done, a feature held because PROJECT wasn't built is looked at again before the next one starts, and is let go or held with a new reason; and a hold that you lifted never comes back.
  - Checked by: test holds_are_looked_at_again
  - Needs: MASTER-1
