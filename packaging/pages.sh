#!/bin/bash
# Puts together the page for browsers and phones, see web/ and
# crates/pideck-session/src/remote.
#
#   packaging/pages.sh directory
set -euo pipefail
cd "$(dirname "$0")/.."
to=$1

install -Dm644 -t "$to" web/*
install -Dm644 -t "$to/fonts" ui/shell/fonts/{Inter-Regular,Inter-SemiBold,JetBrainsMono-Bold,JetBrainsMono-ExtraBold}.ttf
(cd third-party/novnc && find core vendor -name '*.js' -exec install -Dm644 {} "$to/novnc/{}" \;)
