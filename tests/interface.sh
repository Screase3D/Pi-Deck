#!/bin/bash
# Operates the interface with keys and mouse, then opens every page with a
# simulated Pi and fails on any warning from QML. Needs a session bus:
#
#   dbus-run-session -- tests/interface.sh target/debug build/ui/shell [pictures]
set -euo pipefail

daemon_dir=$(realpath "$1")
shell_dir=$(realpath "$2")
pictures=${3:-$(mktemp -d)}
mkdir -p "$pictures"

state=$(mktemp -d)
XDG_CONFIG_HOME=$(mktemp -d)
export XDG_CONFIG_HOME
export QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software

# A few programs, whatever this computer has installed.
programs=$(mktemp -d)
# What opens what depends on them.
export XDG_CONFIG_DIRS=$programs
mkdir -p "$programs/applications"
for name in Alpha Beta Gamma Delta; do
    printf '[Desktop Entry]\nType=Application\nName=%s\nExec=sh %%f\nMimeType=text/plain;image/png;\n' "$name" \
        > "$programs/applications/$name.desktop"
done
export XDG_DATA_HOME=$programs XDG_DATA_DIRS=$programs

# A stand-in for Claude Code, it uses the tools of `pideckctl mcp`.
PATH=$(realpath "$(dirname "$0")")/bin:$daemon_dir:$PATH
export PATH

"$daemon_dir/pideckd" --simulate --state-dir "$state" --cache-dir "$state/cache" &
daemon=$!
trap 'kill "$daemon"' EXIT

ctl=("$daemon_dir/pideckctl" --simulate)
for _ in $(seq 50); do
    "${ctl[@]}" status >/dev/null 2>&1 && break
    sleep 0.1
done
# Something to show in the history and the updates.
"${ctl[@]}" profile turbo >/dev/null
"${ctl[@]}" fan preset cool >/dev/null
"${ctl[@]}" update check >/dev/null

# Not part of an installed interface.
test_program=$shell_dir/../tests/shell-test
if [ -x "$test_program" ]; then
    "$test_program"
    XDG_CONFIG_HOME=$(mktemp -d) "$shell_dir/../tests/desk-test"
fi

"$shell_dir/pideck-shell" --simulate --screenshots "$pictures"

count=$(find "$pictures" -name '*.png' -size +5k | wc -l)
if [ "$count" -lt 9 ]; then
    echo "only $count pages were drawn" >&2
    exit 1
fi
echo "all $count pages fine"
