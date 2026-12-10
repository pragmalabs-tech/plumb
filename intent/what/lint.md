---
id: LINT
why: [SELF-HOSTED, FAST-LOOP]
journey: lint
milestone: M1
owner: hien
---

# Find every problem in intent

Each problem the format can describe is found and reported once, at the right place, with a message that says what to do.

## Why

The loop starts with seeing a problem. A missed problem gets built; a false one teaches people to ignore issues. Every code is specified, tested and stable.

## What

- **LINT-1** Invalid frontmatter, a missing required key, or a malformed bold ID is reported as `parse`.
  - Done when: the `parse` unit tests pass for each of the three cases.
  - Needs: PARSE-2
- **LINT-2** An ID defined twice, retired whats included, is reported as `duplicate-id` at the later one.
  - Done when: the `duplicate-id` unit tests pass, including an active what and a retired one sharing an ID.
  - Needs: PARSE-1
- **LINT-3** A field, hashtag, design attribute, design name or file link that points at nothing is reported as `broken-link`.
  - Done when: examples/shopfront reports REFERRAL-1's missing design at referral-credit.md:16:13, and `review PR #N` in statuses.md is not reported.
  - Needs: PARSE-6
- **LINT-4** Two whats that clash while both are agreed or later are reported as `clash`.
  - Done when: examples/shopfront reports CHECKOUT-5 and REFERRAL-2 at checkout.md:27:14, and a clash with an idea is not reported.
  - Needs: PARSE-6
- **LINT-5** An active what without a Done when is reported as `missing-done-when`.
  - Done when: REFERRAL-3 is reported, and the retired ADDRESS-1 is not.
  - Needs: PARSE-1
- **LINT-6** A what seen by customers with no design is reported as `needs-design`.
  - Done when: REFERRAL-2 is reported, and a what named only by a design's state is not.
  - Needs: PARSE-6
- **LINT-7** A what that says how it is built, rather than what a person gets, is reported as `says-how` with the word that gave it away.
  - Done when: CHECKOUT-6 is reported for "Redis" at checkout.md:30:41, and words under Notes are not reported.
  - Needs: PARSE-1
- **LINT-8** A design that no what links to, and that links to no what, is reported as `orphan-design`.
  - Done when: referral-banner.html is reported, and component pages are not.
  - Needs: PARSE-6
- **LINT-9** A why that no feature serves is reported as `orphan-why`.
  - Done when: FEWER-TICKETS is reported even though a hashtag mentions it.
  - Needs: PARSE-6
- **LINT-10** A rule whose source section changed since it was last checked is reported as `source-changed`, with the old and new hash.
  - Done when: RULE-REFUND is reported with a879d11 and 5d1c0a2 at rules.md:11:5.
  - Needs: PARSE-1
- **LINT-11** A ledger row with missing evidence, or evidence that doesn't fit its status, is reported as `no-evidence`.
  - Done when: RETRY-1 is reported at status.md:13:1, and `review PR #301` counts as evidence for agreed.
  - Needs: PARSE-1
- **LINT-12** A ledger status that isn't in the status list, or a row for an unknown what, is reported as `unknown-status`.
  - Done when: the `unknown-status` unit tests pass for both cases.
  - Needs: PARSE-1
- **LINT-13** An active what that needs or follows a retired one is reported as `retired-linked`.
  - Done when: the `retired-linked` unit tests pass.
  - Needs: PARSE-6
- **LINT-14** A comment on the line above an issue silences it, and the issue is still listed as ignored.
  - Done when: an ignored issue shows with "ignored": true in JSON and does not fail the run.
  - Needs: LINT-1
- **LINT-15** examples/shopfront gives exactly its nine expected issues.
  - Done when: the acceptance test matches expected-issues.json by code, severity, file, line, column and IDs.
  - Needs: LINT-3, LINT-4, LINT-5, LINT-6, LINT-7, LINT-8, LINT-9, LINT-10, LINT-11

- **LINT-16** A what that needs one from a later milestone is reported as `needs-later`.
  - Done when: a what in M1 that needs a what in M3 is reported at its Needs line, and one that needs a what in the same or an earlier milestone is not.
  - Follows: RULE-FIX-SUGGESTED
  - Needs: FORMAT-1
  - Milestone: M1.5

## Notes

Where each issue points, and how a tie is broken, is in [format spec](../../docs/format-spec.md) section 11.
