# More to build in the shop. TRACK needs CHECKOUT and RECEIPT; REORDER and NOTE need TRACK. The
# others have no part in it, though GIFT needs STORY.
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
feature TRACK "Track a parcel" FEWER-TICKETS "CHECKOUT, RECEIPT" agreed
feature RECEIPT "Receipts by email" FEWER-TICKETS "" built
feature STORY "Order history" FEWER-TICKETS "" agreed
feature REORDER "Order again" GROW-ORDERS "TRACK" agreed
feature GIFT "Gift wrapping" GROW-ORDERS "STORY" agreed
feature NOTE "Gift note" FASTER-SIGNUP "TRACK" agreed
