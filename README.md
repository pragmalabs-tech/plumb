# Plumb

Plumb is a native app (Rust + GPUI, styled like Zed) for a product's **why** and **what**. They are kept as plain files in the product's repo, and Claude Code runs in a built-in terminal.

The loop it proves: **open a repo → read intent with live links → see problems → fix them with Claude in the terminal → see the problems go away.**

## Map

| Path | What it is |
|---|---|
| `CLAUDE.md` | Instructions for Claude Code: layout, rules, the self-hosting loop |
| `PROMPT.md` | The message that starts the next piece of work |
| `docs/format-spec.md` | The intent file format and the parser contract |
| `docs/v1-scope.md` | Milestones M1–M6, every control and its result, what is out of scope |
| `docs/architecture.md` | How it is built: crates, types, budgets, dependencies, reusable UI |
| `docs/progress.md` | What works, what's next |
| `intent/` | Plumb's own whys, features and whats, in the format Plumb reads |
| `design/` | Screens (PNG and HTML), colours and sizes |
| `examples/shopfront/` | Fixture repo with 9 deliberate issues |
| `crates/` | `plumb-core`, `plumb-cli`, `plumb-ui`, `plumb-term`, `plumb-app` |

## Build

```bash
cargo test
cargo run -p plumb-cli -- lint examples/shopfront
cargo run -p plumb-cli -- lint .          # Plumb checks its own intent
```
