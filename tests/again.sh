#!/bin/bash
# What was open comes back with the next session, in its workspace.
#
#   dbus-run-session -- tests/again.sh target/debug build/ui/shell
#
# Needs labwc, foot, wlrctl and wtype.
set -euo pipefail
cd "$(dirname "$0")/.."

PATH=$(realpath "$1"):$(realpath "$2"):$PATH
work=$(mktemp -d)
export PATH XDG_RUNTIME_DIR=$work/run XDG_CONFIG_HOME=$work/config XDG_DATA_HOME=$work/data XDG_DATA_DIRS=$work/data
export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman QT_QUICK_BACKEND=software
cp -r packaging/session "$work/keys"
export PIDECK_SESSION_CONFIG=$work/keys PIDECK_SHELL_ARGUMENTS=--simulate
unset WAYLAND_DISPLAY DISPLAY
mkdir -m 700 "$XDG_RUNTIME_DIR"
settings=$XDG_CONFIG_HOME/pideck/shell.ini
mkdir -p "$XDG_CONFIG_HOME/pideck" "$XDG_DATA_HOME/applications"
printf '[General]\nsetup-done=true\nstart-games=false\nreopen=true\n' > "$settings"
printf '[Desktop Entry]\nType=Application\nName=Terminal\nExec=foot\n' > "$XDG_DATA_HOME/applications/foot.desktop"
printf '[Desktop Entry]\nType=Application\nName=Notes\nExec=foot --app-id=notes\n' > "$XDG_DATA_HOME/applications/notes.desktop"

pideckd --simulate --state-dir "$work/state" --cache-dir "$work/cache" > "$work/daemon.log" 2>&1 &
daemon=$!
session=
trap 'kill $session $daemon 2>/dev/null || true' EXIT
begin() {
    unset WAYLAND_DISPLAY
    pideck-session > "$work/session.log" 2>&1 &
    session=$!
    for _ in $(seq 100); do
        for socket in "$XDG_RUNTIME_DIR"/wayland-?; do
            [ -S "$socket" ] && export WAYLAND_DISPLAY=${socket##*/}
        done
        [ -n "${WAYLAND_DISPLAY:-}" ] && break
        sleep 0.1
    done
    is_there app_id:io.github.screase3d.PiDeck
}
is_there() { # what wlrctl looks for
    for _ in $(seq 200); do
        [ -n "$(wlrctl toplevel list "$@" 2>/dev/null)" ] && return
        sleep 0.1
    done
    echo "not there: $*" >&2
    cat "$work/session.log" >&2
    return 1
}

begin
sleep 3
foot --app-id=notes > /dev/null 2>&1 &
is_there app_id:notes
sleep 1
foot > /dev/null 2>&1 &
is_there app_id:foot
sleep 1
# Along to the next workspace.
wtype -M ctrl -M alt -M shift -s 50 -k Right -m shift -m alt -m ctrl
wanted='open-before="[{\"id\":\"notes\",\"space\":1},{\"id\":\"foot\",\"space\":2}]"'
kept() {
    for _ in $(seq 200); do
        grep -qxF "$wanted" "$settings" && return
        sleep 0.1
    done
    grep open-before "$settings" >&2
    return 1
}
kept
echo "ok: what is open is written down"
kill "$session"
wait "$session" || true
rm -f "$XDG_RUNTIME_DIR"/wayland-*
kept

begin
is_there app_id:notes
is_there app_id:foot
is_there app_id:io.github.screase3d.PiDeck state:activated
echo "ok: it is back, behind Pi-Deck"
# Noted again a moment later, now from the windows that have come back.
sleep 8
if ! grep -qxF "$wanted" "$settings"; then
    grep open-before "$settings" >&2
    exit 1
fi
echo "ok: each in its workspace"

# An update brings new keys, and only the interface starts again after it.
sed -i "s|pideck-session key signs|touch $work/pressed|" "$work/keys/rc.xml"
pkill -x pideck-shell
for _ in $(seq 40); do
    sleep 0.5
    wtype -M logo -s 50 -k period -m logo
    [ -e "$work/pressed" ] && break
done
[ -e "$work/pressed" ] || { echo "the compositor still has the old keys" >&2; exit 1; }
echo "ok: new keys after an update"
