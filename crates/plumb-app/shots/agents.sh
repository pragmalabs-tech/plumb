# The shop as a git repo, with a Builder that has a file, a skill and a server, and a real run:
# `plumb run` on the first ready feature, with a stand-in for `claude` (RUN, Notes) that clears it
# as the Master, then works as the Builder until the picture is taken.
set -euo pipefail
root=$(cd "$(dirname "$0")/../../.." && pwd)
bin="$PLUMB_STATE_DIR/bin"

mkdir -p intent/agents .claude/skills/release-notes
cat > intent/agents/builder.md <<'END'
---
id: AGENT-BUILDER
job: builder
model: opus
tools: [Read, Edit, Write, Bash, Glob, Grep]
skills: [release-notes]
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
git init -q -b main
git config user.name Owner
git config user.email owner@example.com
git add -A
git commit -q -m "Open the shop"

mkdir -p "$bin"
cat > "$bin/claude" <<'END'
#!/bin/sh
if grep -q 'You are the Master'; then
    echo '{"type":"result","is_error":false,"result":"","structured_output":{"features":[]}}'
    exit
fi
echo '{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Edit","input":{"file_path":"src/sign-in.ts"}}]}}'
# Until shot.sh stops the run, or its folder is gone.
while [ -f "$0" ]; do sleep 1; done
END
chmod +x "$bin/claude"

# From there, because the folder says which Rust to use.
(cd "$root" && cargo build -q -p plumb-cli)
plumb="${CARGO_TARGET_DIR:-$root/target}/debug/plumb"
echo "\"$plumb\" stop || true" > "$PLUMB_STATE_DIR/after.sh"
PATH="$bin:$PATH" "$plumb" run > "$PLUMB_STATE_DIR/run.log" 2>&1 &
for _ in $(seq 100); do
    if "$plumb" runs | grep -q 'Building · Edit'; then exit 0; fi
    sleep 0.2
done
cat "$PLUMB_STATE_DIR/run.log"
"$plumb" runs
exit 1
