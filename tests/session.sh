#!/bin/bash
# Runs the session without a desktop on a screen that does not exist: a
# program has to open on top of Pi-Deck, fill the screen and give way again.
#
#   dbus-run-session -- tests/session.sh target/debug build/ui/shell [pictures]
#
# Needs labwc, foot, grim, wlrctl and notify-send.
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
printf '[General]\nsetup-done=true\nstart-games=false\n' > "$XDG_CONFIG_HOME/pideck/shell.ini"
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

# It crashes when a window goes while it makes its list.
wlrctl() {
    local result=0
    command wlrctl "$@" || result=$?
    [ "$result" != 139 ] || { result=0; command wlrctl "$@" || result=$?; }
    return "$result"
}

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
at = lambda x, y: pixels[(y * w + x) * 3:(y * w + x) * 3 + 3].hex()
print(*{at(x, y) for x in (1, w - 2) for y in (1, h - 2)})')
# The ground foot has in the look of Pi-Deck.
if [ "$corners" != 141413 ]; then
    echo "the program does not fill the screen, its corners are $corners" >&2
    exit 1
fi
echo "ok: it fills the whole screen"
# What lies on top of programs. A picture has other colours then.
colours() { grim -t ppm - | python3 -c '
import sys
_, w, h, _, pixels = sys.stdin.buffer.read().split(maxsplit=4)
w, h = int(w), int(h)
x0, y0, x1, y1 = (int(float(a) * b) for a, b in zip(sys.argv[1:], (w, h, w, h)))
pixels = pixels[-w * h * 3:]
at = lambda i: pixels[i:i + 3]
print(len({at((y * w + x) * 3) for y in range(y0, y1) for x in range(x0, x1)}))' "$@"; }
appears() { # left, top, right and bottom as shares of the screen, what it means
    local what=$5
    for _ in $(seq 60); do
        if [ "$(colours "$1" "$2" "$3" "$4")" -gt 20 ]; then
            echo "ok: $what"
            return
        fi
        sleep 0.1
    done
    grim "$pictures/session-failure.png"
    echo "nothing there: $what" >&2
    return 1
}
notify-send -a Mail "New message" "It is seen over a program"
appears 0.7 0 1 0.15 "a message appears over a program"
pideck-session key volume-up
appears 0.3 0.75 0.7 0.95 "a key for the volume shows a bar"
pideck-session key keyboard
appears 0 0.65 1 1 "the keyboard on the screen comes up"
picture keyboard
pideck-session key keyboard
sleep 1
pideck-session home
in_front "$own" "the key leads home"
picture start
pideck-session home
in_front foot "and back to the program"
# A second program next to it, with a key.
foot --app-id=second --title=Second --override=colors.background=304060 &
in_front second "a second program opens"
sleep 1
# Groups of windows. The compositor only knows that some are put away.
away() { # how many, what it means
    local list=
    for _ in $(seq 50); do
        list=$(wlrctl toplevel list state:minimized 2>/dev/null || true)
        if [ "$(grep -c . <<< "$list")" = "$1" ]; then
            echo "ok: $2"
            return
        fi
        sleep 0.1
    done
    echo "$2, but: $list" >&2
    return 1
}
pideck-session key space-next
in_front "$own" "a new workspace has only the start page"
away 2 "the programs of the other one are gone"
appears 0.4 0.8 0.6 0.95 "for a moment it says which one this is"
foot --app-id=third --title=Third --override=colors.background=503020 &
in_front third "a program opens there"
pideck-session key space-before
in_front second "back to the first one"
away 1 "the third program is gone"
pideck-session key space-take-next
in_front second "a program can be taken along"
away 1 "only one stays behind"
pideck-session key spaces
in_front "$own" "all of them can be seen"
picture spaces
pideck-session key spaces
in_front second "and it leads back"
# Something else than Pi-Deck brings back a window of another one.
wlrctl toplevel focus app_id:foot
in_front foot "whoever chooses a window gets to where it is"
away 2 "and leaves the others behind"
pideck-session key space-take-next
# It was in front before, so wait until it has moved.
sleep 0.7
in_front foot "all are together"
wlrctl toplevel close app_id:third
wlrctl toplevel focus app_id:second
in_front second "one workspace is left"
away 0 "nothing is gone"
sleep 2
# Small in a corner, above the other one.
corner() { # x and y in hundredths, the colour there, what it means
    local now=
    for _ in $(seq 40); do
        now=$(grim -t ppm - | python3 -c '
import sys
_, w, h, _, pixels = sys.stdin.buffer.read().split(maxsplit=4)
w, h = int(w), int(h)
pixels = pixels[-w * h * 3:]
i = (h * int(sys.argv[2]) // 100 * w + w * int(sys.argv[1]) // 100) * 3
print(pixels[i:i + 3].hex())' "$1" "$2")
        [ "$now" = "$3" ] && { echo "ok: $4"; return; }
        sleep 0.1
    done
    grim "$pictures/session-failure.png"
    echo "$4, but the colour is $now" >&2
    return 1
}
pideck-session key small
in_front foot "the program below gets the keyboard"
corner 80 75 304060 "a program is small in a corner"
corner 20 75 141413 "and the other one is seen beside it"
picture small
pideck-session key small
corner 20 75 304060 "again, and it is in the next corner"
pideck-session key menu
in_front "$own" "the quick menu comes up"
away 1 "the small one makes room for it"
pideck-session key menu
corner 20 75 304060 "and comes back"
for _ in 1 2 3; do pideck-session key small; sleep 0.7; done
in_front second "after the last corner it is large"
corner 80 20 304060 "and fills the screen"
sleep 1
pideck-session key right
sleep 1.5
halves=$(grim -t ppm - | python3 -c '
import sys
_, w, h, _, pixels = sys.stdin.buffer.read().split(maxsplit=4)
w, h = int(w), int(h)
pixels = pixels[-w * h * 3:]
at = lambda x, y: pixels[(y * w + x) * 3:(y * w + x) * 3 + 3].hex()
print(at(w // 4, h * 3 // 4), at(w * 3 // 4, h * 3 // 4))')
if [ "$halves" != "141413 304060" ]; then
    grim "$pictures/session-failure.png"
    echo "they do not share the screen: $halves" >&2
    exit 1
fi
echo "ok: two programs share the screen"
picture halves
pideck-session home
in_front "$own" "from both back to Pi-Deck"
for _ in $(seq 30); do
    views=$(find "$XDG_RUNTIME_DIR/pideck/windows" -name '*.ppm' | wc -l)
    [ "$views" = 2 ] && break
    sleep 0.1
done
if [ "$views" != 2 ]; then
    echo "there are $views pictures of two windows" >&2
    exit 1
fi
echo "ok: both have a picture"
# The interface hears a moment after the compositor that it is in front.
sleep 0.5
pideck-session home
in_front second "and to both again"
pideck-session key menu
in_front "$own" "the quick menu comes up over them"
picture windows
pideck-session key menu
in_front second "and leads back"
pideck-session key fill
sleep 0.5
wlrctl toplevel close app_id:second
# It stumbles over windows that go away while it looks at them.
sleep 1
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
