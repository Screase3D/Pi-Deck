#!/bin/bash
# Runs the session without a desktop on a screen that does not exist: a
# program has to open on top of Pi-Deck, fill the screen and give way again.
#
#   dbus-run-session -- tests/session.sh target/debug build/ui/shell [pictures]
#
# Needs labwc, foot, grim and wlrctl.
set -euo pipefail
cd "$(dirname "$0")/.."

daemon_dir=$(realpath "$1")
shell_dir=$(realpath "$2")
mkdir -p "${3:-/tmp/pideck-session}"
pictures=$(realpath "${3:-/tmp/pideck-session}")

work=$(mktemp -d)
export XDG_RUNTIME_DIR=$work/run XDG_CONFIG_HOME=$work/config XDG_DATA_HOME=$work/data XDG_DATA_DIRS=$work/data
export PATH=$daemon_dir:$shell_dir:$PATH
export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman QT_QUICK_BACKEND=software
export PIDECK_SESSION_CONFIG=$PWD/packaging/session PIDECK_SHELL_ARGUMENTS=--simulate
unset WAYLAND_DISPLAY DISPLAY
mkdir -m 700 "$XDG_RUNTIME_DIR"
mkdir -p "$XDG_CONFIG_HOME/pideck" "$XDG_DATA_HOME/applications"
printf '[General]\nsetup-done=true\n' > "$XDG_CONFIG_HOME/pideck/shell.ini"
printf '[Desktop Entry]\nType=Application\nName=Foot\nExec=foot --title=Test\n' > "$XDG_DATA_HOME/applications/foot.desktop"

pideckd --simulate --state-dir "$work/state" --cache-dir "$work/cache" > "$work/daemon.log" 2>&1 &
daemon=$!
sleep 1
pideck-session > "$work/session.log" 2>&1 &
session=$!
# shellcheck disable=SC2317
finish() {
    local result=$?
    if [ "$result" != 0 ]; then
        echo "--- windows"
        wlrctl toplevel list || true
        grim "$pictures/session-failure.png" || true
        echo "--- session"
        cat "$work/session.log"
    fi
    kill "$session" "$daemon" 2>/dev/null || true
}
trap finish EXIT
for _ in $(seq 100); do
    for socket in "$XDG_RUNTIME_DIR"/wayland-?; do
        [ -S "$socket" ] && export WAYLAND_DISPLAY=${socket##*/}
    done
    [ -n "${WAYLAND_DISPLAY:-}" ] && break
    sleep 0.1
done

own=io.github.screase3d.PiDeck
in_front() { # app, what it means
    local list=
    for _ in $(seq 100); do
        list=$(wlrctl toplevel list state:activated 2>/dev/null || true)
        if [[ $list == "$1: "* ]]; then
            echo "ok: $2"
            return
        fi
        sleep 0.1
    done
    echo "$1 is not in front ($2), but: $list" >&2
    return 1
}
picture() { sleep 0.7; grim "$pictures/session-$1.png"; }

in_front "$own" "Pi-Deck comes up"
sleep 2
# Older ones than in Debian 13 do not know every setting.
if [[ $(labwc --version) != "labwc 0.7."* ]] && grep -F '[ERROR]' "$work/session.log"; then
    echo "labwc does not like rc.xml" >&2
    exit 1
fi
# The button to start the chosen program. A slow computer may not have found
# any programs yet.
for _ in $(seq 8); do
    wlrctl pointer move -5000 -5000
    wlrctl pointer move 117 423
    wlrctl pointer click
    for _ in $(seq 30); do
        [ -n "$(wlrctl toplevel list app_id:foot)" ] && break 2
        sleep 0.1
    done
done
in_front foot "a program opens in front"
picture program
# No desktop, no bar and no frame: every corner has the colour of the program.
corners=$(grim -t ppm - | python3 -c '
import sys
kind, width, height, _, pixels = sys.stdin.buffer.read().split(maxsplit=4)
w, h = int(width), int(height)
pixels = pixels[-w * h * 3:]
at = lambda x, y: pixels[(y * w + x) * 3:][:3].hex()
print(*{at(x, y) for x in (1, w - 2) for y in (1, h - 2)})')
if [ "$corners" != 242424 ]; then
    echo "the program does not fill the screen, its corners are $corners" >&2
    exit 1
fi
echo "ok: it fills the whole screen"
pideck-session home
in_front "$own" "the key leads home"
picture start
pideck-session home
in_front foot "and back to the program"
wlrctl toplevel close app_id:foot
in_front "$own" "Pi-Deck is there when the program ends"
picture end
kill "$session"
for _ in $(seq 50); do
    pgrep -x pideck-shell > /dev/null || { echo "ok: nothing is left of the session"; exit 0; }
    sleep 0.1
done
echo "the interface outlives the session" >&2
exit 1
