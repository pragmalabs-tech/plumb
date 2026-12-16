# The same shop and runs as the board's picture, but the feature that gets proven is ACCOUNT. It has
# a check that takes a picture and a spec that only a person can check. The shop has no app to take
# a picture of, so its check gives sign-up.png, which is cut out of the agreed design. TRACK is
# handed over, and its second check goes on until the picture is taken.
set -euo pipefail
PLUMB_REPO=$(cd "$(dirname "$0")/../../.." && pwd)
export PLUMB_REPO PROVES=ACCOUNT CHECKS=TRACK UNTIL="Checking · command ./follow-a-parcel"
BEFORE=$(cat <<'END'
feature ACCOUNT "An account in one step" "" "New customers create an account without a password." agreed 8 FASTER-SIGNUP
cat >> intent/features/account.md <<'END3'
  - Checked by: shot sign-up
- **ACCOUNT-2** The page feels calm.
  - Done when: nothing moves while it loads.
  - Checked by: hand: hien
END3
echo "| ACCOUNT-2 | agreed | 2026-12-08 | PR #338 |" >> intent/_foundation/status.md
cat >> intent/features/track.md <<'END3'
- **TRACK-2** It follows the parcel to the door.
  - Done when: each stop shows within a minute.
  - Checked by: command ./follow-a-parcel
END3
echo "| TRACK-2 | agreed | 2026-12-02 | PR #332 |" >> intent/_foundation/status.md
printf '#!/bin/sh\nwhile [ -f "%s" ]; do sleep 1; done\n' "$PLUMB_STATE_DIR/bin/claude" > follow-a-parcel
chmod +x follow-a-parcel
cat > intent.toml <<END3
[checks]
shot = "cp '$PLUMB_REPO/crates/plumb-app/shots/{name}.png' {picture}"
END3
END
)
export BEFORE
bash "$(dirname "$0")/board.sh"
