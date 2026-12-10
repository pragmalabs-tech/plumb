---
id: READ
goals: [FAST-LOOP]
journey: read
milestone: M3
owner: hien
---

# Read intent with live links

Markdown opens rendered, and every ID, hashtag, field and file link in it can be hovered and followed.

## Purpose

People read intent far more often than they write it. Reading should feel like a document, with links that answer "what is this?" without leaving the page.

## Specs

- **READ-1** A Markdown file opens rendered, with every link the parser found styled as a link.
  - Done when: checkout.md shows its IDs, field values and the Billing link with a dotted underline.
  - Design: read
  - Follows: RULE-READ-FIRST, RULE-QUIET-LOOK, RULE-ONE-ENGINE
  - Needs: SHELL-1, PARSE-6
- **READ-2** Clicking a link opens its target, scrolled to it, and the target flashes once.
  - Done when: clicking REFERRAL-2 opens referral-credit.md at that spec with one flash.
  - Needs: READ-1
- **READ-3** Hovering a link for 300 ms shows a card with the ID, status, place, text and clashes.
  - Done when: hovering REFERRAL-2 shows its agreed pill, referral-credit.md:17 and the clash with CHECKOUT-5.
  - Needs: READ-1
- **READ-4** The card offers Open, Show in tree, and Send to terminal; sending types the place and never presses Enter.
  - Done when: on REFERRAL-2's card in examples/shopfront, Open shows referral-credit.md at line 17, Show in tree selects REFERRAL-2 in the Tree view, and Send to terminal types "intent/features/referral-credit.md:17" at the prompt with no Enter.
  - Follows: RULE-ONE-RESULT, RULE-REAL-SHELL
  - Needs: READ-3
- **READ-5** Each spec shows its status from the ledger, and hovering the status shows the evidence.
  - Done when: CHECKOUT-5 shows built, and hovering it shows PR #318.
  - Needs: READ-1
- **READ-6** A broken link has a wavy orange underline, and its card explains the problem and offers Fix with Claude.
  - Done when: REFERRAL-1's design link is wavy, and its card shows the issue message.
  - Needs: READ-3
- **READ-7** The Links tab lists what the current file points to and what points to it, grouped by kind.
  - Done when: checkout.md's Links tab shows REFERRAL-2 under clashes and coupon-field under designs.
  - Needs: READ-1
