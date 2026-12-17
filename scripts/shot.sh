#!/usr/bin/env bash
# Takes one picture of the running app: the steps in crates/plumb-app/shots/NAME.steps, played
# on a copy of examples/shopfront (SHOTS-1). `plumb check` runs it for `Checked by: shot NAME`.
# Two runs give the same pixels, and the person's own tabs and layout are never read or changed.
#
# NAME.steps has one step on a line (see crates/plumb-app/src/shot.rs); # starts a comment.
# NAME.sh, when there is one, prepares the copy first. It runs inside it, with PLUMB_STATE_DIR
# set to the state the app will open with, so it can make runs or change files. What it leaves
# running, it ends in an after.sh that it writes to that folder. The programs it puts in that
# folder's bin/ are found before any other, so the app's own workers run a stand-in for `claude`.
#
# When OUT is a folder that exists, every frame that the steps save on the way is put in it too, for
# the README's clip (scripts/loop.sh).
#
# Usage: scripts/shot.sh NAME OUT.png
set -euo pipefail

name=$1 out=$2
root=$(cd "$(dirname "$0")/.." && pwd)
shots="$root/crates/plumb-app/shots"
if [ ! -f "$shots/$name.steps" ]; then
    # No picture and no error: `plumb check` calls that "not found".
    echo "no steps are saved as crates/plumb-app/shots/$name.steps"
    exit 0
fi

# A copy outside any git repo: no branch in the status bar, nothing written to the fixture.
work=$(mktemp -d)
finish() {
    if [ -f "$work/state/after.sh" ]; then
        (cd "$work/shopfront" && bash "$work/state/after.sh") >/dev/null 2>&1 || true
    fi
    rm -rf "$work"
}
trap finish EXIT
cp -R "$root/examples/shopfront" "$work/shopfront"
mkdir "$work/state" "$work/run"
export PLUMB_STATE_DIR="$work/state"
if [ -f "$shots/$name.sh" ]; then
    (cd "$work/shopfront" && bash "$shots/$name.sh")
fi

export PATH="$work/state/bin:$PATH"
# A picture with a terminal in it has a shell of its own there, without the person's prompt.
if [ -x "$work/state/bin/zsh" ]; then export SHELL="$work/state/bin/zsh"; fi

cargo build -q -p plumb-app --features shot --manifest-path "$root/Cargo.toml"
app="${CARGO_TARGET_DIR:-$root/target}/debug/plumb-app"
steps=$(sed -e 's/#.*//' "$shots/$name.steps" | grep -v '^[[:space:]]*$' | paste -sd'|' -)

play=("$app" "$work/shopfront")
if [ "$(uname)" = Darwin ]; then
    # The app draws its own frames for a picture, so its window may be covered; behind the lock
    # screen a Preview's page still isn't drawn.
    while ioreg -n Root -d1 | grep -q '"CGSSessionScreenIsLocked"=Yes'; do sleep 5; done
    play=(caffeinate -dimu "${play[@]}")
fi
# The mouse ends at the top edge of the bar, above its buttons, so nothing is drawn as pointed at.
PLUMB_STILL=1 PLUMB_SHOT="$work/run" \
    PLUMB_STEPS="ready | $steps | move 1100 3 | wait 500 | shot $name | quit" \
    "${play[@]}" >"$work/log" 2>&1 || { cat "$work/log"; exit 1; }
if ! cp "$work/run/$name.png" "$out"; then
    cat "$work/log"
    exit 1
fi
if [ -d "$out" ]; then cp "$work/run/"*.png "$out/"; fi
