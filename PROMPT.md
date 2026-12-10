# Next message for Claude Code

Paste this into `claude`, started in the root of this repo.

---

Read CLAUDE.md, docs/format-spec.md (including §11), docs/v1-scope.md and docs/architecture.md. Then read intent/features/parse.md, intent/features/lint.md and intent/features/cli.md: these are the specs for M1.

Build M1 by following architecture §10, steps 3 to 12, on top of the scaffold in crates/plumb-core and crates/plumb-cli.

- One step per commit. End each commit with `Spec:` trailers for the specs it makes true.
- Every lint code gets its own unit tests.
- Add the shopfront acceptance test (format-spec §11.13), the `graph --json` snapshot, the never-panic sweep and the budget test.

Stop when M1's done-when is met. Show me the output of `plumb lint examples/shopfront` and of `plumb lint .`, and add the ledger rows for the specs that are now built.
