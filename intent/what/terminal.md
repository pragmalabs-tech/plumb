---
id: TERM
why: [FAST-LOOP, FEELS-NATIVE]
journey: fix
milestone: M4
owner: hien
---

# Work with Claude in a built-in terminal

The person's own shell runs in the dock, knows what they are looking at, and turns IDs into places.

## Why

Fixes happen in Claude Code, and Claude Code runs in a terminal. Keeping it beside the intent, with shared context, is what closes the #fix loop.

## What

- **TERM-1** The dock's Terminal tab runs the person's own shell in the repo root, unchanged.
  - Done when: the prompt, aliases and history match the person's usual terminal.
  - Follows: RULE-REAL-SHELL, RULE-UI-APART
  - Needs: SHELL-1
- **TERM-2** The terminal session survives switching tabs and views.
  - Done when: a command left running keeps running after switching Read → Tree → Issues and back.
  - Needs: TERM-1
- **TERM-3** ⌃` shows and focuses the terminal from anywhere; pressing it again returns focus to where it was.
  - Done when: from Source, ⌃` twice puts the cursor back where it was.
  - Needs: TERM-1
- **TERM-4** The context chip shows what the person is looking at, and ⌘⇧I types it at the prompt without pressing Enter.
  - Done when: with CHECKOUT-5 under the cursor, ⌘⇧I types intent/what/checkout.md:25.
  - Follows: RULE-REAL-SHELL
  - Needs: TERM-1, SOURCE-1
- **TERM-5** Typing @ and a known ID, then a space or Enter, becomes @ and the file and line, in any program.
  - Done when: in a running `claude`, typing "@CHECKOUT-6 " sends "@intent/what/checkout.md:30 ".
  - Follows: RULE-REAL-SHELL
  - Needs: TERM-1, PARSE-1
- **TERM-6** IDs and file:line in the output become links on ⌘-hover and open on ⌘-click.
  - Done when: ⌘-clicking CHECKOUT-5 in `git log` output opens it in Read.
  - Needs: TERM-1, READ-2
- **TERM-7** The + button opens another terminal tab.
  - Done when: two tabs run separate shells, and closing one leaves the other running.
  - Needs: TERM-1
