# The same shop and the same runs as the board's picture, with one more feature that is ready. NOTE is
# first in line and SHELF comes after it.
set -euo pipefail
export BEFORE='feature SHELF "Save it for later" "" "A customer puts an item aside and finds it again." agreed 8 GROW-ORDERS'
bash "$(dirname "$0")/board.sh"
