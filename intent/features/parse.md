---
id: PARSE
goals: [SELF-HOSTED, FAST-LOOP]
journey: lint
milestone: M1
owner: hien
---

# Read intent files into one model

Everything Plumb shows comes from one reading of the repo's intent files: every node, link and issue, each with an exact position.

## Purpose

The CLI, CI and the app must agree. If they each read the files their own way, a problem fixed in one would still show in another. One model, read once, is what makes every view trustworthy.

## Specs

- **PARSE-1** Opening a repo in the intent format gives every goal, feature, spec, rule, design, component, journey and linked doc as one model.
  - Done when: the model of examples/shopfront printed as JSON matches the reviewed snapshot.
  - Follows: RULE-DETERMINISTIC, RULE-ONE-ENGINE
- **PARSE-2** A broken file never hides the others; its problem shows as an issue at a position.
  - Done when: every truncation of every fixture file is read without a crash, and each broken one gives a `parse` issue.
  - Follows: RULE-TOLERANT
- **PARSE-3** The same files always give byte-identical output.
  - Done when: two runs over examples/shopfront, and one over a copy in another folder, print identical JSON.
  - Follows: RULE-DETERMINISTIC
- **PARSE-4** Every node, link and issue points at the exact line and column, counting characters, not bytes.
  - Done when: positions in the snapshot match the fixture, including on lines with "·" and "€".
- **PARSE-5** After a change to one file, links and issues are current within 50 ms, even in a repo with 500 intent files.
  - Done when: the budget test on a generated 500-file repo stays under 50 ms in a release build on an M1 Mac.
  - Follows: RULE-BUDGETS
  - Needs: PARSE-1
- **PARSE-6** A link written on one side is shown from both sides.
  - Done when: REFERRAL-2 in examples/shopfront lists CHECKOUT-5 among its incoming clashes.
  - Needs: PARSE-1
- **PARSE-7** Replacing the text at a position and reading the file again gives the expected node.
  - Done when: round-trip tests pass for a spec's text, a field value and a frontmatter value.
  - Needs: PARSE-4

## Not doing

- Reading statuses written next to a spec. Status comes only from the ledger, see #RULE-LOCAL-WRITES and the format spec.

## Notes

Implementation plan: [architecture](../../docs/architecture.md), section 4. Clarified rules: [format spec](../../docs/format-spec.md), section 11.
