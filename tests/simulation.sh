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

# Overclocking: one start on trial, then kept, then taken back.
expect "steps of 25" ctl clock try --mhz 2710
expect "about to start once" ctl clock try --mhz 2700 --mv 10
expect "about to restart" ctl clock test 10
for _ in $(seq 60); do
    ctl clock 2>/dev/null | grep -q "Trial is running" && break
    sleep 0.5
done
expect "CPU 2700 MHz, +10 mV" ctl clock
expect "passed" ctl clock test 60
expect "Kept, entry" ctl clock keep
expect "CPU 2700 MHz" ctl journal
expect "Takes a restart" ctl clock stock
expect "After restart Regular settings" ctl clock

expect "Warning from 75 °C" ctl warn 75
expect "expected: 60 to 85" ctl warn hot
expect "plasma" ctl system
expect "After switching on: pideck" ctl system session pideck
expect "wifi-awake        off" ctl system tweak
expect "wifi-awake on" ctl system tweak wifi-awake on
expect "wifi-awake        on" ctl system tweak
expect "no switch called" ctl system tweak rm-rf on
expect "small letters" ctl system name "My Deck"
expect "Host name pi-deck" ctl system name pi-deck
expect "2 packages, 34 MB" ctl system upgrade
expect "Done" ctl system upgrade --yes
expect "1 system packages updated" ctl journal
expect "cannot be taken back" ctl undo "$(ctl journal | grep -m1 "system packages" | awk '{print $1}')"
expect "412 MB" ctl system clean
expect "Done" ctl system clean downloads
expect "Done" ctl system clean orphans
expect "unused packages removed" ctl journal
expect "cannot be reached" ctl share add missing.example Games
expect "Connected: spiele" ctl share add nas.example Spiele --user deck <<< secret
expect "//nas.example/Spiele" ctl share
expect "already there" ctl share add nas.example Spiele
expect "shared folder //nas.example/Spiele connected" ctl journal
expect "Undone" ctl undo "$(ctl journal | grep -m1 "shared folder" | awk '{print $1}')"
expect "disconnected" ctl journal
expect "PSP emulator" ctl app
expect "Done" ctl app install ppsspp
expect "PPSSPP installed" ctl journal
expect "not in the catalogue" ctl app install bash
expect "Undone" ctl undo "$(ctl journal | grep -m1 "PPSSPP installed" | awk '{print $1}')"
expect "PPSSPP removed" ctl journal
# One job at a time.
sleep 4
expect "not a package" ctl app install apt:krita-
expect "not a program" ctl app install apt:Krita
expect "Done" ctl app install apt:krita
expect "krita installed" ctl journal
expect "krita" ctl app installed
expect "Undone" ctl undo "$(ctl journal | grep -m1 "krita installed" | awk '{print $1}')"
expect "krita removed" ctl journal
sleep 4

expect "Available" ctl update check
expect "does not install anything" ctl update install
expect "failed" ctl journal
stop -TERM
echo "all good"
