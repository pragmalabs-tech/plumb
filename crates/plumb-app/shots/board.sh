# The shop as a git repo with more to build and more ideas than a column shows, and real runs with
# a stand-in for `claude` (RUN, Notes). As the Master it holds GIFT. As the Shaper it makes the
# wish list a feature and asks who can see it, when a picture discusses that. As the Builder it asks about
# SIGNUP, hands over STORY, whose check fails twice, and KEEP, which waits to be accepted; then it
# works on TRACK until the picture is taken.
set -euo pipefail
root=$(cd "$(dirname "$0")/../../.." && pwd)
bin="$PLUMB_STATE_DIR/bin"

feature() { # ID, title, what it needs, what it does, status, day, goal
    # Another picture can ask for only some of them.
    case " ${ONLY:-$1} " in *" $1 "*) ;; *) return 0 ;; esac
    cat > "intent/features/$(echo "$1" | tr '[:upper:]' '[:lower:]').md" <<END2
---
id: $1
goals: [$7]
needs: [$3]
---

# $2

$4

## Specs

- **$1-1** $4
  - Done when: a customer can do it from their order page.
  - Checked by: command test -f done-$1
END2
    echo "| $1-1 | $5 | 2026-12-0$6 | PR #33$6 |" >> intent/_foundation/status.md
}
feature STORY "Order history" "" "A customer sees every order they made." agreed 1 FEWER-TICKETS
feature TRACK "Track a parcel" "RECEIPT" "A customer sees where their parcel is." agreed 2 FEWER-TICKETS
feature GIFT "Gift wrapping" "" "A customer can have an order wrapped." agreed 3 GROW-ORDERS
feature REORDER "Order again" "STORY, TRACK" "A customer orders the same things again." agreed 4 GROW-ORDERS
feature KEEP "Keep the cart for next time" "" "A customer finds their cart as they left it." agreed 7 GROW-ORDERS
feature NOTE "Gift note" "" "A customer adds a note to an order." agreed 5 GROW-ORDERS
feature RECEIPT "Receipts by email" "" "A customer gets a receipt for each order." built 6 FEWER-TICKETS
# What another picture needs besides.
eval "${BEFORE:-}"
# The feature that gets proven.
export PROVES="${PROVES:-KEEP}"
# Another picture can have TRACK handed over, with a check that goes on until it's taken.
export CHECKS="${CHECKS:-}"
mkdir -p intent/ideas
n=0
while read -r words; do
    n=$((n + 1))
    printf -- '---\nid: IDEA-%s\ndate: 2026-12-0%s\n---\n\n%s\n' "$n" "$n" "$words" > "intent/ideas/$n.md"
done <<'END2'
Pay in three parts
A wish list you can share
Tell me when it's back in stock
Pick up in the shop
Points for every order
Sizes that fit me
A dark theme
Reviews with pictures
END2
git init -q -b main
git config user.name Owner
git config user.email owner@example.com
git add -A
git commit -q -m "Open the shop"

mkdir -p "$bin"
cat > "$bin/claude" <<'END2'
#!/bin/sh
asked=$(cat)
answer() { echo '{"type":"result","is_error":false,"result":"","structured_output":'"$1"'}'; exit; }
case $asked in
*'You are the Master'*)
    answer '{"features":[{"id":"GIFT","clear":false,"why":"It changes the same screen as TRACK."}]}' ;;
*'You are the Shaper'*)
    # The wish list, when a picture discusses it: two specs and a question. `recommended` counts
    # from 1, and any other answer is refused until the talk breaks off.
    cat > intent/features/wish.md <<'END3'
---
id: WISH
goals: [GROW-ORDERS]
---

# A wish list you can share

Customers keep things for later, and send the list to someone who wants to give a present.

## Specs

- **WISH-1** A customer keeps an item for later.
  - Done when: the item is on their list after they come back the next day.
  - Checked by: test wish_is_kept
- **WISH-2** A customer sends their list to someone.
  - Done when: who gets the link sees the same items.
  - Checked by: test wish_is_shared
END3
    answer '{"feature":"WISH","says":"I wrote two specs: keeping an item, and sending the list. One thing is still open.","changes":[],"question":{"question":"Who can see a wish list?","choices":[{"label":"Only who has the link","note":"The customer decides who gets it."},{"label":"Nobody but the customer","note":"Then it can’t be shared."}],"recommended":1,"why":"A list can say more about someone than they want strangers to know."}}' ;;
*'Build the feature SIGNUP'*)
    answer '{"outcome":"question","spec":"ADDRESS-2","question":"Is a phone number needed for delivery?","suggestion":"No."}' ;;
*'You are the Validator'*)
    answer '{"specs":[{"id":"'"$PROVES"'-1","proven":true,"why":"It fails without the change."}]}' ;;
*'Build the feature STORY'*)
    answer '{"outcome":"done"}' ;;
*"Build the feature ${CHECKS:-no one}"*)
    touch "done-$CHECKS"
    git add "done-$CHECKS"
    git commit -q -m "Build it"
    answer '{"outcome":"done"}' ;;
*"Build the feature $PROVES"*)
    touch "done-$PROVES"
    git add "done-$PROVES"
    git commit -q -m "Build it"
    answer '{"outcome":"done"}' ;;
esac
does() { echo '{"type":"assistant","message":{"content":[{"type":"tool_use","name":"'"$1"'","input":{'"$2"'}}]}}'; }
does Read '"file_path":"intent/features/track.md"'
does Grep '"pattern":"parcel"'
echo '{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Edit","input":{"file_path":"src/parcel.ts"}}]}}'
# Until shot.sh stops the run, or its folder is gone.
while [ -f "$0" ]; do sleep 1; done
END2
chmod +x "$bin/claude"

# From there, because the folder says which Rust to use. The app is built here too, so that the
# build is under a minute old in every picture.
(cd "$root" && cargo build -q -p plumb-cli && cargo build -q -p plumb-app --features shot)
plumb="${CARGO_TARGET_DIR:-$root/target}/debug/plumb"
export PATH="$bin:$PATH"
echo "\"$plumb\" stop || true" > "$PLUMB_STATE_DIR/after.sh"
log="$PLUMB_STATE_DIR/run.log"
for f in SIGNUP STORY "$PROVES"; do
    # SIGNUP is in the shop already, in a file with another name.
    if [ "$f" != SIGNUP ] && [ ! -f "intent/features/$(echo "$f" | tr '[:upper:]' '[:lower:]').md" ]; then
        continue
    fi
    # It ends without a build to accept, which isn't a success.
    "$plumb" run "$f" >> "$log" 2>&1 || true
done
"$plumb" run TRACK >> "$log" 2>&1 &
for _ in $(seq 100); do
    if "$plumb" runs | grep -q "${UNTIL:-Building · Edit}"; then exit 0; fi
    sleep 0.2
done
cat "$log"
"$plumb" runs
exit 1
