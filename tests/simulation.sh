#!/bin/bash
# Runs the daemon in the simulation and uses it through the command line.
#
#   dbus-run-session -- tests/simulation.sh target/debug
set -euo pipefail

bin=${1:-target/debug}
work=$(mktemp -d)
export LANG=C
unset LC_ALL LC_MESSAGES

ctl() { "$bin/pideckctl" --simulate "$@"; }
start() {
    "$bin/pideckd" --simulate --state-dir "$work/state" --cache-dir "$work/cache" &
    daemon=$!
    for _ in $(seq 50); do
        ctl status >/dev/null 2>&1 && return
        sleep 0.1
    done
    echo "the daemon does not answer" >&2
    exit 1
}
stop() {
    kill "$1" "$daemon"
    wait "$daemon" || true
}
expect() {
    local wanted=$1
    shift
    local got
    got=$("$@" 2>&1) || true
    if ! grep -qF -- "$wanted" <<<"$got"; then
        echo "FAILED: '$*' should contain '$wanted', got:" >&2
        echo "$got" >&2
        exit 1
    fi
    echo "ok: $*"
}
trap 'kill "$daemon" 2>/dev/null || true' EXIT

start
expect "Profile        Balance" ctl status
expect "undo 1" ctl profile quiet
expect "at most 1800 MHz" ctl status
expect "Already set" ctl profile quiet
expect "undo 2" ctl fan set 40:10 60:50 80:100
expect "must rise" ctl fan set 60:50 40:10
expect "Undone, entry 3" ctl undo 1
expect "already undone" ctl undo 1
expect "no journal entry 99" ctl undo 99

# A crash must not lose anything.
stop -KILL
start
expect "Custom curve" ctl fan
expect "Balance" ctl profile
expect "undone" ctl journal

expect "Available" ctl update check
expect "does not install anything" ctl update install
expect "failed" ctl journal
stop -TERM
echo "all good"
