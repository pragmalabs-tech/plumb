---
id: WORDING
goals: [FAST-LOOP, SELF-HOSTED]
journey: lint
milestone: M8
owner: hien
---

# Words that say what, the same way every time

Intent reads the same in every file: specs say what a person gets, every Done when can be checked, and each thing has one name. Plumb checks this from the first run, and each repo can set its own words.

## Purpose

Wording is where intent goes vague without anyone noticing: a spec that names the database, a Done when that says "fast", a coupon called a voucher in one file. Plumb ships default wording checks, as it ships default statuses, so they work in a new repo. A repo's own lists in `_foundation/glossary.md` replace the defaults, and `[lint]` in `intent.toml` turns any check off. Wording lives in the glossary rather than a separate specs folder, so there is one file to read and keep current.

## Specs

- **WORDING-1** `says-how` works in a repo that lists no how words, using a built-in starter list; a repo's own `## How words` replaces it.
  - Done when: in a repo whose glossary has no `## How words`, "Cache coupon checks in Redis" reports `says-how`, and with a `## How words` list only that list's words are reported.
  - Follows: RULE-FIX-SUGGESTED
- **WORDING-2** A spec that uses a word the glossary says not to use is reported as `wrong-term`, and the fix names the glossary's term.
  - Done when: with `- **Coupon** (not: voucher, promo code) …` in the glossary, a spec saying "voucher" reports `wrong-term` at that word, and `plumb fix` suggests "Coupon".
  - Follows: RULE-FIX-SUGGESTED
- **WORDING-3** A Done when that uses a vague word with no number is reported as `vague-done-when`; a built-in list applies unless the glossary has `## Vague words`.
  - Done when: "Done when: checkout feels fast" is reported, and "Done when: checkout loads in under 2 s" is not.
  - Follows: RULE-FIX-SUGGESTED
