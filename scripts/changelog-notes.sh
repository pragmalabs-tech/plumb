#!/usr/bin/env bash
# Prints one version's section of CHANGELOG.md, without its heading: the release notes.
# Usage: scripts/changelog-notes.sh <version> [CHANGELOG.md]
set -euo pipefail
version=${1:?version, such as 0.2.0}
file=${2:-CHANGELOG.md}
awk -v v="$version" '
  /^## / { if (found) exit; if (index($0, "[" v "]")) { found = 1; next } }
  found { print }
' "$file" | sed -e '/./,$!d'
