# The shop as a git repo, and a run whose Builder asks about SIGNUP, so there is a session to open.
# Both the agent and the session in the terminal are a stand-in for `claude` (RUN, Notes).
set -euo pipefail
root=$(cd "$(dirname "$0")/../../.." && pwd)
bin="$PLUMB_STATE_DIR/bin"
git init -q -b main
git config user.name Owner
git config user.email owner@example.com
git add -A
git commit -q -m "Open the shop"

mkdir -p "$bin"
cat > "$bin/claude" <<'END2'
#!/bin/sh
if [ "$1" = --resume ]; then
    # In the terminal. The line that was typed has this copy's folder in it, so it's cleared.
    printf '\033[2J\033[3J\033[HSession %s goes on here.\n\n> Is a phone number needed for delivery?\n' "$2"
    while [ -f "$0" ]; do sleep 1; done
    exit
fi
asked=$(cat)
answer() { echo '{"type":"result","is_error":false,"result":"","structured_output":'"$1"'}'; exit; }
echo '{"type":"system","subtype":"init","session_id":"signup-1","tools":["StructuredOutput"]}'
case $asked in
*'You are the Master'*) answer '{"features":[{"id":"SIGNUP","clear":true,"why":"Nothing is in its way."}]}' ;;
esac
answer '{"outcome":"question","spec":"SIGNUP-1","question":"Is a phone number needed for delivery?","suggestion":"No."}'
END2
# The terminal's shell, with a prompt that is the same on every Mac (see shot.sh).
cat > "$bin/zsh" <<'END2'
#!/bin/sh
export PS1='$ ' BASH_SILENCE_DEPRECATION_WARNING=1
exec /bin/bash --noprofile --norc -i
END2
chmod +x "$bin/claude" "$bin/zsh"

(cd "$root" && cargo build -q -p plumb-cli && cargo build -q -p plumb-app --features shot)
export PATH="$bin:$PATH"
# It ends with a question and no build to accept, which isn't a success.
"${CARGO_TARGET_DIR:-$root/target}/debug/plumb" run SIGNUP > "$PLUMB_STATE_DIR/run.log" 2>&1 || true
