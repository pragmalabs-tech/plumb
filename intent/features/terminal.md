---
id: TERM
goals: [FAST-LOOP, FEELS-NATIVE, NATIVE-TERMINAL]
journey: fix
milestone: M4
owner: hien
---

# Work with Claude in a built-in terminal

The person's own shell runs in the dock, knows what they are looking at, and turns IDs into places.

## Purpose

Fixes happen in Claude Code, and Claude Code runs in a terminal. Keeping it beside the intent, with shared context, is what closes the #fix loop.

## Specs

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
  - Done when: with CHECKOUT-5 under the cursor, ⌘⇧I types intent/features/checkout.md:25.
  - Follows: RULE-REAL-SHELL
  - Needs: TERM-1, SOURCE-1
- **TERM-5** Typing @ and a known ID, then a space or Enter, becomes @ and the file and line, in any program.
  - Done when: in a running `claude`, typing "@CHECKOUT-6 " sends "@intent/features/checkout.md:30 ".
  - Follows: RULE-REAL-SHELL
  - Needs: TERM-1, PARSE-1
- **TERM-6** IDs and file:line in the output become links on ⌘-hover and open on ⌘-click.
  - Done when: ⌘-clicking CHECKOUT-5 in `git log` output opens it in Read.
  - Needs: TERM-1, READ-2
- **TERM-7** The + button opens another terminal tab.
  - Done when: two tabs run separate shells, and closing one leaves the other running.
  - Needs: TERM-1
- **TERM-8** Scrolling in a program that handles the mouse itself, such as `claude`, scrolls that program, and scrolling in the shell scrolls the history.
  - Done when: in a `claude` session longer than the screen, the wheel scrolls back to the first message; in zsh after `seq 1 5000`, the wheel scrolls back to 1.
  - Milestone: M10
  - Follows: RULE-REAL-SHELL
  - Needs: TERM-1
- **TERM-9** A scrollbar shows where the view is in the history and can be dragged.
  - Done when: after `seq 1 5000` a thumb appears at the bottom, dragging it to the top shows line 1, and typing returns to the prompt.
  - Milestone: M10
  - Follows: RULE-QUIET-LOOK
  - Needs: TERM-1
- **TERM-10** Dragging a selection past the top or bottom edge scrolls the history and extends the selection, and keeps scrolling while the pointer is held there.
  - Done when: after `seq 1 5000`, pressing on the last line and dragging above the terminal scrolls until line 1 is in view without moving the mouse further, and ⌘C copies every line from 1 to 5000; dragging back below the bottom edge scrolls down again; a unit test checks that a pointer above the view scrolls the display and moves the selection end into the history.
- **TERM-11** When the program has asked for the mouse (Claude Code, vim, less), presses, drags and releases go to the program, so it selects and scrolls its own history. Shift+drag still makes Plumb's own selection, and ⌘-click still opens links.
  - Done when: in `claude` with an answer taller than the screen, dragging from its end to above the terminal makes Claude select back to the start, and after the release the text is on the clipboard; Shift+drag selects in Plumb as it does in zsh; unit tests check the bytes for press, drag and release in SGR (`CSI < 0;x;y M`, `CSI < 32;x;y M`, `CSI < 0;x;y m`) and in the older encoding, that drags are sent only when the program asked for motion (modes 1002/1003), and that nothing is sent when it didn't ask for the mouse.
