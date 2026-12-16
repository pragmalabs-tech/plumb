# The shop as a git repo with a stand-in for `claude` (RUN, Notes) that plays the Shaper. The talks
# are real: the steps begin them in the app, and its own worker runs each turn. About the wish list
# it asks who can see it. About RECEIPT, which is built, it changes one spec.
set -euo pipefail
bin="$PLUMB_STATE_DIR/bin"
mkdir -p intent/ideas "$bin"
cat > intent/ideas/wish.md <<'END2'
---
id: IDEA-WISH
date: 2026-12-01
---

A wish list you can share
END2
cat > intent/features/parcel.md <<'END2'
---
id: PARCEL
goals: [FEWER-TICKETS]
needs: [RECEIPT]
---

# Track a parcel

A customer sees where their parcel is.

## Specs

- **PARCEL-1** A customer sees where their parcel is.
  - Done when: the place is on their order page.
  - Checked by: test parcel_place
END2
cat > intent/features/receipt.md <<'END2'
---
id: RECEIPT
goals: [FEWER-TICKETS]
---

# Receipts by email

A customer gets a receipt for each order.

## Specs

- **RECEIPT-1** A customer gets a receipt for each order.
  - Done when: it is in their mailbox within a minute.
  - Checked by: test receipt_arrives
- **RECEIPT-2** The receipt shows the total.
  - Done when: the total is the last line.
  - Checked by: test receipt_total
END2
cat >> intent/_foundation/status.md <<'END2'
| RECEIPT-1 | built | 2026-12-02 | PR #336 |
| RECEIPT-2 | built | 2026-12-02 | PR #336 |
| PARCEL-1 | agreed | 2026-12-03 | review PR #337 |
END2
git init -q -b main
git config user.name Owner
git config user.email owner@example.com
git add -A
git commit -q -m "Open the shop"

cat > "$bin/claude" <<'END2'
#!/bin/sh
asked=$(cat)
answer() { echo '{"type":"result","is_error":false,"result":"","structured_output":'"$1"'}'; exit; }
case $asked in
*'The feature RECEIPT, in'*)
    sed 's/shows the total\./shows the total and each item./' intent/features/receipt.md > receipt.new
    cat receipt.new > intent/features/receipt.md
    rm receipt.new
    answer '{"feature":"RECEIPT","says":"The receipt now lists each item above the total.","changes":[{"spec":"RECEIPT-2","why":"You said people ask what they paid for."}]}' ;;
esac
cat > intent/features/wish.md <<'END3'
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
  - Checked by: test wish_is_kept
- **WISH-2** A customer sends their list to someone.
  - Done when: who gets the link sees the same items.
  - Checked by: test wish_is_shared
END3
answer '{"feature":"WISH","says":"I wrote two specs: keeping an item, and sending the list. One thing is still open.","changes":[],"question":{"question":"Who can see a wish list?","choices":[{"label":"Only who has the link","note":"The customer decides who gets it."},{"label":"Everyone who searches for the name","note":"Friends find it without asking."},{"label":"Nobody but the customer","note":"Then it can’t be shared."}],"recommended":1,"why":"A list can say more about someone than they want strangers to know."}}'
END2
chmod +x "$bin/claude"
