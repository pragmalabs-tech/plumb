#!/bin/sh
# Installs the plumb CLI from a GitHub release (RELEASE-5), and Plumb.app with --app on macOS.
#   curl -fsSL https://raw.githubusercontent.com/pragmalabs-tech/plumb/main/scripts/install.sh | sh
#   curl -fsSL …/install.sh | sh -s -- --app
# PLUMB_VERSION=0.2.0 picks a version (default: latest). PLUMB_INSTALL_DIR sets where the CLI
# goes (default: ~/.local/bin). Every download is checked against the release's SHA256SUMS.
set -eu

repo=pragmalabs-tech/plumb
dir=${PLUMB_INSTALL_DIR:-$HOME/.local/bin}
app=no
[ "${1:-}" = "--app" ] && app=yes

if [ -n "${PLUMB_BASE_URL:-}" ]; then
  base=$PLUMB_BASE_URL # a mirror, or file:// for testing
elif [ -n "${PLUMB_VERSION:-}" ]; then
  base="https://github.com/$repo/releases/download/v${PLUMB_VERSION#v}"
else
  base="https://github.com/$repo/releases/latest/download"
fi

case "$(uname -s)-$(uname -m)" in
  Darwin-*) cli=plumb-cli-macos-universal.tar.gz ;;
  Linux-x86_64) cli=plumb-cli-linux-x86_64.tar.gz ;;
  Linux-aarch64 | Linux-arm64) cli=plumb-cli-linux-aarch64.tar.gz ;;
  *) echo "plumb: no build for $(uname -s) $(uname -m)" >&2; exit 1 ;;
esac

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

fetch() { curl -fsSL "$base/$1" -o "$tmp/$1"; }
check() {
  want=$(grep " $1\$" "$tmp/SHA256SUMS" | cut -d' ' -f1)
  if command -v sha256sum >/dev/null; then got=$(sha256sum "$tmp/$1" | cut -d' ' -f1)
  else got=$(shasum -a 256 "$tmp/$1" | cut -d' ' -f1); fi
  [ -n "$want" ] && [ "$want" = "$got" ] || { echo "plumb: checksum mismatch for $1" >&2; exit 1; }
}

fetch SHA256SUMS
fetch "$cli"
check "$cli"
mkdir -p "$dir"
tar -xzf "$tmp/$cli" -C "$tmp"
install -m 755 "$tmp/plumb" "$dir/plumb"
echo "plumb: installed $("$dir/plumb" --version) to $dir/plumb"
case ":$PATH:" in *":$dir:"*) ;; *) echo "plumb: add $dir to your PATH" ;; esac

if [ "$app" = yes ]; then
  [ "$(uname -s)" = Darwin ] || { echo "plumb: Plumb.app is macOS only" >&2; exit 1; }
  fetch Plumb-macos.zip
  check Plumb-macos.zip
  dest=/Applications
  [ -w "$dest" ] || dest="$HOME/Applications"
  mkdir -p "$dest"
  rm -rf "$dest/Plumb.app"
  ditto -x -k "$tmp/Plumb-macos.zip" "$dest"
  echo "plumb: installed Plumb.app to $dest"
fi
