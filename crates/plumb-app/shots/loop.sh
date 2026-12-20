# The shop as a git repo, with a stand-in for `claude` (RUN, Notes) that plays every agent: the
# Shaper asks one question and then has its answer, the Master lets the feature go, the Builder takes
# a few seconds and commits, and the Validator finds it proven. The talk, the copy of the repo, the
# checks and the merge are real. The steps begin each of them in the app.
set -euo pipefail
bin="$PLUMB_STATE_DIR/bin"
mkdir -p "$bin" intent/ideas
# Signing in is done, so that the wish list is the only feature that can be built.
perl -pi -e 's{^\| GOOGLE-1 .*}{| GOOGLE-1 | built | 2026-11-30 | PR #306 |}' intent/_foundation/status.md
# Agree and accept write the commit as evidence, which this shop's statuses.md doesn't name.
cat > intent.toml <<'E2'
[evidence]
agreed = "review PR #N or commit SHA"
built = "PR #N or commit SHA"
E2
git init -q -b main
git config user.name Owner
git config user.email owner@example.com
git add -A
git commit -q -m "Open the shop"

cat > "$bin/claude" <<'E2'
#!/bin/sh
asked=$(cat)
answer() { echo '{"type":"result","is_error":false,"result":"","structured_output":'"$1"'}'; exit; }
does() { echo '{"type":"assistant","message":{"content":[{"type":"tool_use","name":"'"$1"'","input":{'"$2"'}}]}}'; }
case $asked in
*'You are the Master'*)
    answer '{"features":[{"id":"WISH","clear":true,"why":"Nothing else changes the same screens."}]}' ;;
*'You are the Validator'*)
    sleep 4
    answer '{"specs":[{"id":"WISH-1","proven":true,"why":"The check fails without the change."},{"id":"WISH-2","proven":true,"why":"Both people get the same items."}]}' ;;
*'Build the feature WISH'*)
    does Read '"file_path":"intent/features/wish.md"'
    sleep 2
    does Edit '"file_path":"src/wish-list.ts"'
    mkdir -p src tests
    echo 'export const keep = (list, item) => [...list, item];' > src/wish-list.ts
    sleep 2
    does Edit '"file_path":"tests/wish-list.test.ts"'
    echo 'keeps an item; shares the list' > tests/wish-list.test.ts
    sleep 2
    does Bash '"command":"npm test"'
    sleep 2
    git add -A
    git commit -q -m "Keep and share a wish list"
    answer '{"outcome":"done"}' ;;
esac
# Its second turn is the one after the owner's answer.
seen=items
says='{"feature":"WISH","says":"I wrote two specs: keeping an item, and sending the list. One thing is still open.","changes":[],"question":{"question":"Who can see a wish list?","choices":[{"label":"Only who has the link","note":"The customer decides who gets it."},{"label":"Everyone who searches for the name","note":"Friends find it without asking."}],"recommended":1,"why":"A list can say more about someone than they want strangers to know."}}'
if [ -f intent/features/wish.md ]; then
    seen='items, and who has no link sees nothing'
    says='{"feature":"WISH","says":"Only who has the link sees the list. Nothing is open any more.","changes":[{"spec":"WISH-2","why":"You said only who has the link."}]}'
fi
cat > intent/features/wish.md <<E3
---
id: WISH
goals: [GROW-ORDERS]
---

# A wish list you can share

Customers keep things for later, and send the list to someone who wants to give a present.

## Purpose

People who shop for a present buy more when they know what is wanted.

## Specs

- **WISH-1** A customer keeps an item for later.
  - Done when: the item is on their list after they come back the next day.
  - Checked by: command grep -q keeps tests/wish-list.test.ts
- **WISH-2** A customer sends their list to someone.
  - Done when: who gets the link sees the same $seen.
  - Checked by: command grep -q shares tests/wish-list.test.ts
E3
answer "$says"
E2
chmod +x "$bin/claude"
