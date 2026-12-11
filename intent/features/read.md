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
- **READ-8** A code block shows its language and colours its code the way the person's editor would.
  - Done when: the HTML example under "4. Designs" in docs/format-spec.md shows "html" in a bar above the code, with tags, attributes, strings and the comment in different colours; a block with no language, or one Plumb doesn't know, shows plain monospace with no label.
  - Milestone: M13
  - Follows: RULE-QUIET-LOOK, RULE-FEW-DEPS, RULE-BUDGETS
  - Needs: READ-1
- **READ-9** A code block has a Copy button in the bar above it, and its long lines scroll sideways instead of wrapping.
  - Done when: Copy on the "2. Folder layout" block in docs/format-spec.md puts exactly its text on the clipboard and shows "Copied" for a second; a 200-character line stays on one line and the block scrolls sideways under the trackpad.
  - Milestone: M13
  - Follows: RULE-ONE-RESULT
  - Needs: READ-1
- **READ-10** A Mermaid flowchart is drawn as a diagram, boxes and arrows laid out in the direction it is written.
  - Done when: "Dependency direction" in docs/architecture.md shows plumb-cli, plumb-core, plumb-app, plumb-ui and plumb-term as five boxes, left to right, with four arrows: from plumb-cli and plumb-app into plumb-core, and from plumb-app into plumb-ui and plumb-term.
  - Milestone: M13
  - Follows: RULE-QUIET-LOOK, RULE-FEW-DEPS, RULE-TOLERANT
  - Needs: READ-1
- **READ-11** A Mermaid diagram Plumb can't draw shows its source as a code block with one line saying why, never an error or a blank.
  - Done when: a `sequenceDiagram` block shows as code under "Plumb draws Mermaid flowcharts only", and a flowchart with an unclosed `[` shows as code under the line and column of the problem.
  - Milestone: M13
  - Follows: RULE-TOLERANT
  - Needs: READ-10

- **READ-12** Dragging across rendered Markdown selects its text, across paragraphs, headings, list items, tables and code blocks, and the selection is highlighted.
  - Done when: in docs/format-spec.md, dragging from "A repo" in §1 to the end of the heading "2. Folder layout" highlights exactly that text in the selection colour, and the highlight stays while scrolling and after the mouse is released.
  - Follows: RULE-READ-FIRST, RULE-QUIET-LOOK, RULE-UI-APART
  - Needs: READ-1
- **READ-13** ⌘C copies the selection as the text on screen: a link copies as its text, paragraphs are split by a blank line, list items keep their marker, and code keeps its line breaks and indentation.
  - Done when: copying a selection that spans a paragraph with an ID link, a two-item list and two lines of a code block puts that text on the clipboard exactly as a golden file says; ⌘A then ⌘C copies the whole rendered file.
  - Follows: RULE-ONE-RESULT
  - Needs: READ-12
- **READ-14** Double-click selects a word, triple-click selects a paragraph or list item, and Shift-click extends the selection.
  - Done when: in docs/format-spec.md, double-clicking "parser" selects only that word, triple-clicking selects its whole paragraph, and Shift-clicking two paragraphs below extends the selection to there.
  - Needs: READ-12
- **READ-15** Selecting never fights links: a click on a link still opens it, a drag that starts on a link selects text and opens nothing, and no hover card appears while dragging.
  - Done when: in examples/shopfront/intent/features/checkout.md, clicking REFERRAL-2 on CHECKOUT-5's Clashes line opens it; dragging from the middle of that link to the end of the line selects the text, opens nothing, and shows no card; a click anywhere clears the selection.
  - Follows: RULE-ONE-RESULT
  - Needs: READ-12, READ-2, READ-3
- **READ-16** Right-clicking a selection shows Copy, Copy as Markdown and Send to terminal; Copy as Markdown copies the source lines it covers, and Send to terminal types its place as `path:first-last` without pressing Enter.
  - Done when: selecting CHECKOUT-5 and its Done when in examples/shopfront and choosing Copy as Markdown copies source lines 25–26, with `**CHECKOUT-5**` and `Done when:`; Send to terminal types `intent/features/checkout.md:25-26` at the prompt and nothing runs.
  - Follows: RULE-ONE-RESULT, RULE-REAL-SHELL, RULE-SAME-LOOK
  - Needs: READ-12

## Notes

READ-8 uses the tree-sitter highlighter that gpui-component already has for Source, with a short list of languages turned on (Rust, Bash, JSON, TOML, YAML, HTML, CSS, JavaScript, TypeScript, Python, Go and Markdown). They took the release binary from 16 to 21.4 MB; it must stay under SHELL-7's 30 MB.

READ-10 draws Mermaid without a web view or Node. `plumb-core` parses the flowchart subset (`flowchart` or `graph`, `TD`/`TB`/`LR`/`RL`/`BT`, nodes with `[ ]`, `( )`, `{ }` and `(( ))`, edges `-->`, `---`, `-.->`, `==>`, with or without `|label|`) into nodes and edges. The Read view lays them out in layers and paints them the way Tree paints its edges. Styling lines (`classDef`, `style`, `click`) are skipped.

READ-12 to READ-16 put selection in the rich text of plumb-ui, so the hover card and the Links tab can take it later; the text is laid out per block, so a selection is a start and an end in block order, and copying walks the blocks between them. READ-16 opens in the same menu as MENU-3 (already built; it isn't listed under Needs because MENU-3 ships in a later milestone than READ). Copy as Markdown uses the source range the parser already keeps for every block (RULE-ONE-ENGINE).
