---
id: CLI
goals: [SELF-HOSTED, FAST-LOOP]
journey: lint
milestone: M1
owner: hien
---

# Check intent from the command line

Anyone can check a repo's intent in a terminal or in CI, without the app.

## Purpose

CI is where intent stays honest after the app is closed. The same checks run in a pull request, on a laptop, and inside Plumb's own terminal.

## Specs

- **CLI-1** Running `plumb lint` in a repo lists every issue as file:line:col, code and message.
  - Done when: `plumb lint examples/shopfront` prints the nine issues, one per line, sorted by file and position.
  - Needs: LINT-15
- **CLI-2** `plumb lint --json` gives the same issues in a form other tools can read.
  - Done when: the output parses as JSON and matches expected-issues.json under the acceptance rules.
  - Needs: CLI-1
- **CLI-3** `plumb graph --json` prints the whole model.
  - Done when: the output for examples/shopfront matches the reviewed snapshot byte for byte.
  - Needs: PARSE-3
- **CLI-4** `plumb show ID` prints a node: its text, where it is, its fields, and its links in both directions.
  - Done when: `plumb show CHECKOUT-5` lists REFERRAL-2 under clashes and coupon-field under designs.
  - Needs: PARSE-6
- **CLI-5** `plumb status ID` prints the status, since when, and the evidence.
  - Done when: `plumb status CHECKOUT-5` prints "CHECKOUT-5 · built since 2026-12-08 · PR #318".
  - Needs: PARSE-1
- **CLI-6** CI fails when intent has errors and passes when it has only warnings.
  - Done when: the exit code is 1 for examples/shopfront, 0 for a repo with warnings only, and 2 for a missing folder.
  - Needs: CLI-1
- **CLI-7** Checking a repo is instant and the tool is small enough to download in CI without caching.
  - Done when: `plumb lint examples/shopfront` finishes in under 20 ms, and the release binary is under 5 MB.
  - Follows: RULE-BUDGETS, RULE-FEW-DEPS
  - Needs: CLI-1
- **CLI-8** `plumb plan` shows each milestone's specs with their status, so anyone can see how far a release has got.
  - Done when: `plumb plan` in this repo lists M1 before M1.5 before M2, each with counts by status, and specs with no milestone last.
  - Needs: FORMAT-1
  - Milestone: M1.5
