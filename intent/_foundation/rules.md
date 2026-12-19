# Rules

What every Plumb spec must respect. Each rule comes from a section of the docs, so when the docs change, `plumb lint .` says which rules to recheck.

## Rules

- **RULE-DETERMINISTIC** The same files always give byte-identical output, sorted by file and then by position.
  - Source: docs/format-spec.md#10-what-the-parser-must-guarantee
  - Source hash: 49c2502
- **RULE-TOLERANT** One bad file never stops the rest from being read; its problem becomes an issue with a position.
  - Source: docs/format-spec.md#10-what-the-parser-must-guarantee
  - Source hash: 49c2502
- **RULE-LOCAL-WRITES** In the owner's checkout, Plumb writes only under `intent/`, and only when the owner saves, puts an idea in, approves, discusses, agrees, drops, answers, sets up an agent or moves a mission; agents commit only on their own branch in their own copy of the repo; only the owner's Accept merges one into `main`; and nothing is ever pushed.
  - Source: docs/v1-scope.md#decided-defaults
  - Source hash: 339fa8b
- **RULE-ONE-RESULT** Every control has exactly one result, written in the scope doc before it is built.
  - Source: docs/v1-scope.md#every-control-and-what-it-does
  - Source hash: 43e30ea
- **RULE-REAL-SHELL** The terminal is the person's own shell; the only thing Plumb rewrites is `@ID`.
  - Source: docs/v1-scope.md#terminal-right-dock
  - Source hash: 6d172a7
- **RULE-QUIET-LOOK** Every screen is native, quiet and dark, with the colours and sizes from the design reference.
  - Source: design/README.md#look
  - Source hash: f0adb62
- **RULE-READ-FIRST** Markdown opens rendered; the source is one key away.
  - Source: CLAUDE.md#rules-for-the-ui
  - Source hash: a2f62c8
- **RULE-BUDGETS** Plumb stays inside its speed and size budgets, and each budget is checked by a test or in CI.
  - Source: docs/architecture.md#5-budgets-tested-not-hoped-for
  - Source hash: 129f19d
- **RULE-SAME-LOOK** A control that appears in two places looks and behaves the same in both.
  - Source: docs/architecture.md#7-plumb-ui-the-reusable-layer
  - Source hash: ea568e1
- **RULE-ONE-ENGINE** The command line, CI and the app read intent with one engine and give the same answers; the app never reads intent text on its own.
  - Source: docs/architecture.md#1-goals-that-shape-every-choice
  - Source hash: ae8a85e
- **RULE-UI-APART** The look and the terminal know nothing about intent, so other views and other apps can reuse them.
  - Source: docs/architecture.md#dependency-direction
  - Source hash: 7d3093f
- **RULE-FEW-DEPS** Every dependency is listed with the reason it earns its place; anything else is written in a few lines or left out.
  - Source: docs/architecture.md#6-dependencies
  - Source hash: 2e8a4d4
- **RULE-FIX-SUGGESTED** Every issue, in any repo, comes with a suggested fix from the fix guide, the same in the command line, the app and the prompt for Claude.
  - Source: docs/fix-guide.md#fix-guide
  - Source hash: 9ad601d
- **RULE-SAFE-FIX** A suggested fix follows the format's writing rules: edit in place, retire rather than delete, never reuse a number, never touch files outside intent.
  - Source: docs/format-spec.md#9-writing-rules-for-people-and-agents
  - Source hash: 468a521
