# Progress

## Works

- **M1 is done: the engine (`plumb-core`) and the `plumb` CLI.**
  - `plumb lint examples/shopfront` gives exactly the 9 expected issues, each with a fix line from `docs/fix-guide.md`.
  - `plumb graph --json` is deterministic and checked against a golden file.
  - Commands: `lint [--json]`, `graph --json`, `show`, `status`, `fix`, `rehash`, `next-id`.
  - 102 tests: every lint code, the acceptance test, the never-panic sweep over every truncation of every fixture file, CLI exit codes.
  - Budgets: one update in a 500-file repo takes 5.4 ms in release (budget 50 ms). `plumb lint` takes under 10 ms. The binary is 1.05 MB (budget 5 MB).
- **Plumb lints itself clean**: 3 whys, 11 features, 81 whats, 14 rules. CI runs the check.
- **The self-improvement loop works.** Editing architecture §6 made Plumb flag RULE-FEW-DEPS; after rechecking the rule, `plumb rehash` cleared it.

- **M1.5 is done.**
  - Plumb's own graph was analysed; the gaps found are written up in `intent/what/format.md`.
  - Milestones are in the format, with `needs-later` and `plumb plan`.
  - GPUI is pinned: `gpui-kit =0.13.0` on Rust 1.100.1. The spike opens Plumb's layout from the `plumb-ui` tokens, first frame in about 124 ms, binary 16.2 MB.

## Next

- M2: add the root `rust-toolchain.toml` (1.100.1), add gpui-kit to `plumb-ui` and `plumb-app`, then build the shell.

## Not built yet (on purpose)

- Render blocks for the Read view (architecture §4.2). They come with M3, when there is a view to test them against.

## Decisions

- 2026-12-10: Use `lexopt` instead of clap, for size and compile time.
- 2026-12-10: Use `saphyr` for YAML, because it gives node positions.
- 2026-12-10: No GPUI dependency until M2. Pin it then (architecture O1).
- 2026-12-10: Format clarifications are in format-spec §11 (1–18).
- 2026-12-10: Fix suggestions live in `docs/fix-guide.md` and belong to the engine, so the CLI and the app give the same advice in any repo.
- 2026-12-10: Architecture decisions show up in intent as rules sourced from `docs/architecture.md`.
- 2026-12-10: A hand-written HTML scanner replaces html5ever, and golden files replace insta. Both mean fewer dependencies (RULE-FEW-DEPS).
- 2026-12-10: `commit SHA` is evidence for built, so solo work can fill the ledger (FORMAT-2). `unfollowed-rule` is opt-in through `[lint]` in `intent.toml`, which can set any code to error, warning or off (FORMAT-3). Plumb turns it on.
- 2026-12-10: GPUI comes only through `gpui-kit =0.13.0`; it needs Rust 1.100.1 (architecture §6, O1).
