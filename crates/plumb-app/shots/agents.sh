# The same shop and the same runs as the board's picture, so the Builder has one feature in hand and
# asks about another, with a Builder that has a file, a skill and a server: one of each, so that its
# whole page is in view.
set -euo pipefail
mkdir -p intent/agents .claude/skills/release-notes
cat > intent/agents/builder.md <<'END'
---
id: AGENT-BUILDER
job: builder
model: opus
tools: [Read, Edit, Write, Bash, Glob, Grep]
skills: [release-notes]
servers: [catalog]
time: 1h
---

# Builder

Follow the shop's own style.
END
cat > .claude/skills/release-notes/SKILL.md <<'END'
---
name: release-notes
description: Write what changed for customers, in plain words. Use before each release.
---
END
echo '{"mcpServers": {"catalog": {"command": "npx", "args": ["shop-catalog", "--read-only"]}}}' > .mcp.json
bash "$(dirname "$0")/board.sh"
