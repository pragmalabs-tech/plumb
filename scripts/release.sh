#!/usr/bin/env bash
# Cuts a release (RELEASE-2): checks the version is semver and newer, sets it in Cargo.toml,
# dates the changelog's Unreleased section, commits "Release vX.Y.Z" and makes the tag.
# It never pushes: `git push origin main vX.Y.Z` is the person's step, and the tag starts
# .github/workflows/release.yml.
# Usage: scripts/release.sh <X.Y.Z[-pre]>
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

new=${1:?usage: scripts/release.sh X.Y.Z}
new=${new#v}
semver='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z.-]+)?$'
[[ $new =~ $semver ]] || { echo "release: $new is not semver (X.Y.Z or X.Y.Z-pre)"; exit 1; }

[[ $(git branch --show-current) == main ]] || { echo "release: switch to main first"; exit 1; }
[[ -z $(git status --porcelain) ]] || { echo "release: commit or stash your changes first"; exit 1; }
git rev-parse -q --verify "refs/tags/v$new" >/dev/null && { echo "release: tag v$new already exists"; exit 1; }

cur=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)

# X.Y.Z-pre sorts before X.Y.Z (semver §11); compare the numbers, then the pre-release.
newer() { # is $1 > $2 ?
  local a=${1%%-*} b=${2%%-*}
  if [[ $a != "$b" ]]; then
    [[ $(printf '%s\n%s\n' "$a" "$b" | sort -t. -k1,1n -k2,2n -k3,3n | tail -1) == "$a" ]]
    return
  fi
  local pa= pb=
  [[ $1 == *-* ]] && pa=${1#*-}
  [[ $2 == *-* ]] && pb=${2#*-}
  if [[ -z $pa ]]; then [[ -n $pb ]]; return; fi
  [[ -z $pb ]] && return 1
  [[ $(printf '%s\n%s\n' "$pa" "$pb" | sort -V | tail -1) == "$pa" && $pa != "$pb" ]]
}

if [[ $new == "$cur" ]]; then
  # The first release of a version already in Cargo.toml, such as 0.1.0.
  git rev-parse -q --verify "refs/tags/v$cur" >/dev/null && { echo "release: v$cur is already released; pick a newer version"; exit 1; }
elif ! newer "$new" "$cur"; then
  echo "release: $new is not newer than $cur"
  exit 1
fi

grep -q '^## Unreleased' CHANGELOG.md || { echo "release: CHANGELOG.md has no '## Unreleased' section"; exit 1; }
notes=$(awk '/^## Unreleased/{f=1;next} /^## /{if(f)exit} f' CHANGELOG.md | sed '/^[[:space:]]*$/d')
[[ -n $notes ]] || { echo "release: the Unreleased section of CHANGELOG.md is empty; say what changed first"; exit 1; }

echo "release: checking before tagging…"
cargo run -q -p plumb-cli -- lint .

if [[ $new != "$cur" ]]; then
  sed -i.bak "/^\[workspace.package\]/,/^\[/s/^version = \".*\"/version = \"$new\"/" Cargo.toml && rm Cargo.toml.bak
  cargo update -q --workspace --offline
fi
today=$(date +%Y-%m-%d)
V="$new" D="$today" perl -0pi -e 's/^## Unreleased\n/## Unreleased\n\n## [$ENV{V}] - $ENV{D}\n/m' CHANGELOG.md

git add Cargo.toml Cargo.lock CHANGELOG.md
git commit -q -m "Release v$new"
git tag -a "v$new" -m "Plumb v$new"
echo "release: made commit and tag v$new. To publish: git push origin main v$new"
