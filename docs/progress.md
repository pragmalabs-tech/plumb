# Progress

## Works

- Repo, docs and fixture are in place. The product is named Plumb, and the format keeps the `intent` names.
- Plan: `docs/architecture.md`. Spec clarifications: `docs/format-spec.md` §11.
- Plumb's own intent: `intent/` (3 whys, 9 features, rules sourced from the docs).
- Workspace scaffold: five crates.
  - `plumb-core` has the real model types and `LineIndex`, with tests.
  - The CLI parses its arguments and prints the (still empty) graph.

## Next

- M1, steps 3–12 in `docs/architecture.md` §10.

## Decisions

- 2026-12-10: Use `lexopt` instead of clap, for size and compile time.
- 2026-12-10: Use `saphyr` for YAML, because it gives node positions.
- 2026-12-10: No GPUI dependency until M2. Pin it then (architecture O1).
- 2026-12-10: Format clarifications 1–14 are in format-spec §11.
