---
id: DESIGNS
goals: [FAST-LOOP]
journey: read
milestone: M13
owner: hien
---

# See and organize every design

The Designs view shows every design in the repo on one screen, sorted under the features they show, with the specs, states and rules each one proves. It also lists the specs that still need a design.

## Purpose

Designs are linked to specs, but today the only way to find them is the project panel, one file at a time. Nobody can see which features have designs, which designs have fallen behind their specs, or which designs show nothing. The parser already knows all of this, so the view only has to show it.

## Specs

- **DESIGNS-1** The Designs view shows a card for every design, with its name, short ID, its states, and the specs and rules it links to.
  - Done when: on examples/shopfront, Designs in the view switcher can be clicked and shows 4 cards; the coupon-field card reads "D-COUPON · 3 states: empty, valid, invalid" with CHECKOUT-5, CHECKOUT-6, RULE-A11Y and RULE-COPY as links.
  - Follows: RULE-QUIET-LOOK, RULE-SAME-LOOK, RULE-ONE-ENGINE
  - Needs: SHELL-1, PARSE-1
- **DESIGNS-2** Cards are grouped by the feature of the specs they show, and a design that shows no spec sits in a last group, Not linked, with its issue.
  - Done when: on examples/shopfront, Checkout holds checkout-totals and coupon-field, Sign in with Google holds signup-google, and Not linked holds referral-banner with the orphan-design warning; clicking the warning opens Issues at that issue.
  - Needs: DESIGNS-1, LINT-8
- **DESIGNS-3** Each card shows how far its design has got: the least advanced status among the specs it shows.
  - Done when: coupon-field shows idea (CHECKOUT-5 is built, CHECKOUT-6 is idea), checkout-totals shows live, signup-google shows agreed, and referral-banner shows no status.
  - Needs: DESIGNS-1
- **DESIGNS-4** A filter box narrows the cards to the designs whose name, short ID, feature, spec or rule matches what is typed.
  - Done when: typing CHECKOUT-6 leaves only coupon-field, typing RULE-A11Y leaves coupon-field and signup-google, and Esc clears the filter and shows all 4.
  - Needs: DESIGNS-1
- **DESIGNS-5** Clicking a card fills the dock's Design tab; double-clicking it opens the design in the system browser.
  - Done when: clicking coupon-field shows its states, each with its specs and rules, its components (sf-input, sf-button, sf-message) and its issues, and every ID in the tab opens its target; double-clicking the card opens coupon-field.html in the browser.
  - Follows: RULE-ONE-RESULT, RULE-SAME-LOOK
  - Needs: DESIGNS-1
- **DESIGNS-6** A Components switch shows the component pages in the design system, each with its variants and the designs that use it.
  - Done when: on examples/shopfront, Components shows sf-button, sf-input and sf-message; sf-message lists success, error and info, and is used by coupon-field and referral-banner.
  - Needs: DESIGNS-1
- **DESIGNS-7** Below the cards, the specs that need a design are listed from lint, and **New design** on one of them writes a design file that shows that spec.
  - Done when: in a copy of examples/shopfront, the list shows REFERRAL-2; New design writes `intent/designs/referral-2.html` with the design header and one `data-state="default" data-spec="REFERRAL-2"` section, opens it in Source, and needs-design for REFERRAL-2 is gone after the re-parse.
  - Follows: RULE-LOCAL-WRITES, RULE-ONE-RESULT
  - Needs: DESIGNS-1, LINT-6
- **DESIGNS-8** Each card shows a picture of its design, made by macOS from the HTML file and cached outside the repo.
  - Done when: the first time Designs opens on examples/shopfront, the 4 pictures appear within 1 s while the view stays usable, the second time they appear at once, editing coupon-field.html refreshes only its picture, and `git status` in the repo shows no change.
  - Follows: RULE-BUDGETS, RULE-LOCAL-WRITES, RULE-FEW-DEPS
  - Needs: DESIGNS-1

## Not doing

- Rendering HTML inside Plumb. GPUI doesn't render HTML, and a web view would break the size budget. The picture comes from Quick Look, and the full design opens in the browser.
- The Tokens switch and the per-state design page (design/screens/08). They come after the gallery is in use.
- Moving or renaming designs from the view. Files move in the person's editor or with Claude, and the links follow the names.

## Notes

The view follows design/screens/07-designs-later. A design's feature is the feature of each spec its states link to, or that names it in `Design:`; a design that shows specs from two features appears in both groups. The status order is the one in `_foundation/statuses.md` (idea → agreed → built → live).

DESIGNS-7 is the only control here that writes a file, and it writes only under `intent/designs/`. The template is the smallest design that passes lint: the `<!-- intent: design -->` header, a title, and one state that names the spec.

DESIGNS-8 runs `qlmanage -t` (part of macOS) on a background thread and keeps the PNGs in `~/Library/Caches/Plumb/`, keyed by the file's hash. On Linux, and while a picture is being made, the card shows its state names instead.

When DESIGNS-1 is built, SHELL-5's list of disabled views becomes Board and Agent.
