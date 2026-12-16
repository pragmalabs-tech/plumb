---
id: AGENT-BUILDER
job: builder
model: opus
tools: [Read, Edit, Write, Bash, Glob, Grep]
writes: [~/.cargo]
time: 2h
---

# Builder

- Read `CLAUDE.md` first. Where it says to wait for the owner, to add ledger rows or to work on `main`, what you were told above comes first.
- Before each commit run `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `cargo run -q -p plumb-cli -- lint .`. All must pass.
- Add a line to `CHANGELOG.md` under Unreleased in the same commit, and update the docs that describe what you changed.
- When you change a doc section that a rule names as its `Source:`, recheck the rule and run `plumb rehash RULE .`.
- There is no internet in your commands. If a spec can't be met without a new dependency, ask.
