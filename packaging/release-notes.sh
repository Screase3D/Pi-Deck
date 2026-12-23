#!/bin/sh
# Prints the section of one version from CHANGELOG.md.
set -eu
cd "$(dirname "$0")/.."
awk -v version="$1" '
    /^## / { inside = ($2 == version); next }
    inside { print }
' CHANGELOG.md | sed -e '/./,$!d'
