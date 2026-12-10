---
id: DOCS
goals: [FAST-LOOP, SELF-HOSTED]
journey: read
milestone: M11
owner: hien
---

# Docs and designs inside Plumb

The docs that rules point to, and the designs that specs point to, can be read in Plumb next to the intent.

## Purpose

Rules cite sections of docs, and specs cite designs, but today the project panel lists only `intent/`. Checking a rule against its source means leaving the app, and Plumb's own mockups sit outside `intent/`, so none of its specs link to a design.

## Specs

- **DOCS-1** The project panel has a Docs section that lists the Markdown files in the repo's docs folders, `docs/` unless `intent.toml` names others.
  - Done when: Plumb's repo shows docs/format-spec.md, docs/architecture.md and docs/v1-scope.md under Docs, and a repo with `docs = ["handbook/"]` shows that folder instead.
  - Needs: SHELL-1
- **DOCS-2** A doc opens rendered, with IDs and hashtags as links and hover cards, and Plumb never changes it.
  - Done when: a doc that mentions #SHELL-1 shows it as a link with a hover card, Source shows the text without letting it be changed, and ⌘S writes nothing.
  - Follows: RULE-LOCAL-WRITES, RULE-READ-FIRST, RULE-ONE-ENGINE
  - Needs: DOCS-1, READ-2
- **DOCS-3** A rule's Source opens the doc at the section it names.
  - Done when: clicking the Source of RULE-BUDGETS opens docs/architecture.md scrolled to "5. Budgets", and the heading flashes once.
  - Needs: DOCS-2
- **DOCS-4** Plumb's own screens live with its intent, and the specs they show link to them.
  - Done when: Plumb's Read, Source, Tree and Issues screens are in its designs folder, the READ, SOURCE, TREE and FIX specs they show name them in `Design:`, and `plumb lint .` reports no `orphan-design`.
  - Follows: RULE-QUIET-LOOK

## Not doing

- Editing docs in Plumb. Docs belong to the code; they change in the person's editor and in PRs.

## Notes

DOCS-1 adds a `docs` key to `intent.toml` (format-spec §8). DOCS-4 moves the HTML of the four v1 screens to `intent/designs/` with the `<!-- intent: design -->` header; the PNGs and the later screens stay in `design/screens/`, since no spec shows those yet.
