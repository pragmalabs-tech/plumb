# The same shop and the same runs as the board's picture: the Builder works on TRACK. What is agreed
# names its review here, so that the README's picture has no warning about it.
set -euo pipefail
BEFORE=$(cat <<'END'
perl -pi -e 's{\| agreed \| (\S+) \| PR}{| agreed | $1 | review PR}' intent/_foundation/status.md
END
)
export BEFORE
bash "$(dirname "$0")/board.sh"
