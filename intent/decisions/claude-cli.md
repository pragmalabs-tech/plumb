---
id: DEC-CLAUDE-CLI
decided_by: hien
date: 2026-12-15
---

# Agents run on the Claude Code CLI

What runs an agent, and who pays for it.

## Question

Plumb itself works offline, but an agent needs a model. What should Plumb start?

## Options

- **The Claude Code CLI** The `claude` already installed, with the owner's own sign-in. Plumb never calls a model itself.
- **An adapter, as Zed's agent panel uses** A chat inside Plumb's own window, and one more part to install and keep working.
- **A local model** Fully offline, but usually weaker at long coding work, and a second kind of agent to support.

## Choice

**The Claude Code CLI.** The app keeps working offline; only agents need internet. Limits are counted in failed checks and time, and money shows only when Claude Code is signed in with an API key.
