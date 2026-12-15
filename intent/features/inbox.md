---
id: INBOX
goals: [STEER-BY-SPECS]
journey: edit
needs: [STAGES]
milestone: M15
owner: hien
---

# Ideas are kept in the owner's words

Each idea is its own small file, kept as it was said, and linked to the feature it becomes.

## Purpose

An idea is worth keeping before anyone knows where it fits. Today it must become a spec in a feature first, or it stays in chat.

## Specs

- **INBOX-1** An idea is a file in `intent/ideas/` with an ID, a date and the words as said. A goal is optional.
  - Done when: an idea with no goal lints clean, shows in `plumb graph --json` in the Idea stage with its words unchanged, and an unknown goal is a `broken-link`.
  - Checked by: test ideas_are_read
  - Follows: RULE-TOLERANT, RULE-DETERMINISTIC
  - Needs: STAGES-2
- **INBOX-2** An idea that became a feature, or was dropped, says so, and no longer counts as waiting.
  - Done when: `became: CHECKOUT` links both ways in `plumb show`, `dropped:` keeps the reason, and neither idea is listed as waiting by `plumb plan`.
  - Checked by: test ideas_end
  - Needs: INBOX-1

## Not doing

- Saving ideas from the app or the command line. That comes with the screens in F3.

## Notes

Agent files (`intent/agents/`) aren't in F1: they come with the runner in F2, which is the first thing to read them.
