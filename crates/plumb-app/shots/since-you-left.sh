# The same shop and the same runs as the board's picture, and what the owner saw when Plumb was last
# in front: before STORY, KEEP, SIGNUP and TRACK were built, RECEIPT was merged and GIFT was held.
# The day is a fixed one, so that two runs give the same picture.
set -euo pipefail
bash "$(dirname "$0")/board.sh"
runs=$(dirname "$(find "$PLUMB_STATE_DIR" -name holds.json | head -1)")
cat > "$runs/left.json" <<'END2'
{"at": 1764600000, "cards": {
  "CHECKOUT": "waits for you to agree it.",
  "RETRY": "waits for you to agree it.",
  "NOTE": "is ready to build.",
  "REFERRAL": "waits for fixes of 2 errors in its specs.",
  "REORDER": "waits for STORY, TRACK."
}}
END2
