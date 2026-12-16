# The same shop and the same runs as the board's picture, with only as many features as fit at the
# size it opens with. REFERRAL waits for CHECKOUT, so there is a line between them.
set -euo pipefail
perl -pi -e 's/^id: REFERRAL$/id: REFERRAL\nneeds: [CHECKOUT]/' intent/features/referral-credit.md
ONLY="TRACK RECEIPT" bash "$(dirname "$0")/board.sh"
