---
id: SOURCE
goals: [FAST-LOOP]
journey: edit
milestone: M3
owner: hien
---

# Edit intent as text

The raw file is one key away, with the parser's view of it shown in place.

## Purpose

Small fixes are faster by hand than by asking anyone. Editing should show at once whether the change fixed the problem.

## Specs

- **SOURCE-1** ⌘/ switches between rendered and source at the same spec, both ways.
  - Done when: with the cursor on CHECKOUT-5, ⌘/ twice comes back to CHECKOUT-5.
  - Design: source
  - Follows: RULE-READ-FIRST
  - Needs: READ-1
- **SOURCE-2** Each spec line shows its status and evidence after it, read-only.
  - Done when: CHECKOUT-5's line ends with "● built · PR #318", which can't be edited.
  - Needs: SOURCE-1
- **SOURCE-3** Issues are underlined where they are, and hovering shows the message.
  - Done when: "Redis" in CHECKOUT-6 has a wavy underline with the says-how message.
  - Needs: SOURCE-1, LINT-15
- **SOURCE-4** ⌘S saves, and every view updates.
  - Done when: removing "Redis" from CHECKOUT-6 and saving drops the count to 8 issues everywhere.
  - Follows: RULE-LOCAL-WRITES
  - Needs: SOURCE-1, PARSE-5
- **SOURCE-5** The Problems panel lists this file's issues, and clicking one puts the cursor on it.
  - Done when: clicking the clash in checkout.md puts the cursor at line 27, column 14.
  - Needs: SOURCE-3
- **SOURCE-6** The Intent tab shows what the parser read for the spec under the cursor.
  - Done when: with the cursor on CHECKOUT-5, the tab shows its fields, status and JSON.
  - Needs: SOURCE-1
