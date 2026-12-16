---
id: BUG
goals: [STEER-BY-SPECS, PROVEN-SPECS]
journey: fix
milestone: M18
owner: hien
needs: [SHAPE, DESK]
---

# Report a bug and get it fixed

You say what is wrong. If a spec already says how it should work, there is nothing to discuss.

## Purpose

A bug put in as an idea would be discussed like a new feature, which is slow, and nothing would stop it from coming back.

## Specs

- **BUG-1** You report a bug in your own words, in the same box as an idea.
  - Done when: the words are saved before any agent runs; then it says that this is a bug and in which feature, and one click corrects either.
  - Checked by: test a_bug_is_reported
- **BUG-2** A bug against an agreed spec is fixed without a discussion.
  - Done when: it goes to Ready with the spec it breaks named, no word of that spec changes, and the only thing asked of you is to accept the fix.
  - Checked by: test a_broken_spec_needs_no_discussion
  - Needs: BUG-1
- **BUG-3** A fix starts with a test that fails because of the bug.
  - Done when: Plumb itself runs that test on `main` without the fix and sees it fail, then with the fix and sees it pass; you see both results in Accept; and without both the fix can't reach Accept.
  - Checked by: test a_fix_starts_with_a_failing_test
  - Needs: BUG-2
- **BUG-4** A bug that no spec covers, or that a spec asks for, comes to you as a question.
  - Done when: with no spec, one new spec is suggested and nothing is built before you agree it; when it works as its spec says, you see that spec and can reopen the feature or leave it.
  - Checked by: test a_bug_without_a_spec_asks
  - Needs: BUG-1
- **BUG-5** A bug that can't be reproduced is never fixed by a guess.
  - Done when: the agent asks you for what is missing, the code is unchanged, and your answer lets it go on.
  - Checked by: test no_fix_without_the_bug
  - Needs: BUG-3
- **BUG-6** A fix goes before new features and has its own card.
  - Done when: a ready fix is the first in `plumb next`, its card on the board names the feature it belongs to, the feature keeps its own stage, and a build that is running isn't stopped.
  - Checked by: test fixes_go_first
  - Checked by: shot board-bug
  - Needs: BUG-2

## Not doing

- Reading bugs from GitHub issues, Jira or crash reports.
- Saying how bad a bug is. Fixes are done in the order they were reported.
