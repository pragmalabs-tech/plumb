# 18 more features for GROW-ORDERS, which has two.
set -euo pipefail
feature() { # ID, title, goal, what it needs, status
    cat > "intent/features/$(echo "$1" | tr '[:upper:]' '[:lower:]').md" <<END
---
id: $1
goals: [$3]
needs: [$4]
---

# $2

A customer can do this by themselves.

## Specs

- **$1-1** $2 works on a phone too.
  - Done when: a customer can do it from their order page.
  - Checked by: command test -f done-$1
END
    if [ "$5" != idea ]; then
        echo "| $1-1 | $5 | 2026-12-01 | PR #331 |" >> intent/_foundation/status.md
    fi
}
while IFS='|' read -r id title needs status; do
    feature "$id" "$title" GROW-ORDERS "$needs" "$status"
done <<'END'
STORY|Order history||built
TRACK|Track a parcel||built
RECEIPT|Receipts by email||built
WISH|A wish list||built
SIZES|Sizes that fit||built
PHOTOS|Pictures of every side||built
STOCK|Back in stock||built
SEARCH|Search that finds it||built
REVIEWS|Reviews with pictures||agreed
BUNDLE|Buy it as a set||agreed
POINTS|Points for every order||agreed
PARTS|Pay in three parts||agreed
REORDER|Order again|PARTS|agreed
GIFT|Gift wrapping|PARTS|agreed
NOTE|Gift note|GIFT|agreed
PICKUP|Pick up in the shop||idea
SHARE|Share a cart||idea
NIGHT|Delivery at night||idea
END
