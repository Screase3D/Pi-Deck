#!/bin/bash
# Runs install.sh against a release on this computer.
#
#   tests/install.sh dist/pideck_*_arm64.deb          apt and sudo are replaced
#   tests/install.sh dist/pideck_*_arm64.deb --real   really installs, for CI
set -euo pipefail
cd "$(dirname "$0")/.."

package=$(realpath "$1")
mode=${2:-}
file=$(basename "$package")
version=${file#pideck_} version=${version%_arm64.deb}
work=$(mktemp -d)
site=$work/site
mkdir -p "$site/latest/download" "$site/download/v$version" "$work/bin"
cp "$package" "$site/latest/download/"
(cd "$site/latest/download" && sha256sum "$file" > SHA256SUMS)
cp "$site/latest/download/"* "$site/download/v$version/"

python3 -u -m http.server --bind 127.0.0.1 --directory "$site" 0 > "$work/port" 2> "$work/server.log" &
server=$!
trap 'kill "$server"' EXIT
port=
for _ in $(seq 50); do
    port=$(sed -n 's/.* port \([0-9]*\) .*/\1/p' "$work/port")
    [ -n "$port" ] && break
    sleep 0.1
done
export PIDECK_DOWNLOAD="http://127.0.0.1:$port"

if [ "$mode" != --real ]; then
    # Pretends to be a Raspberry Pi and writes down what would happen.
    cat > "$work/bin/dpkg" <<'STUB'
#!/bin/sh
if [ "$1" = --print-architecture ]; then echo arm64; else exec /usr/bin/dpkg "$@"; fi
STUB
    cat > "$work/bin/apt-get" <<STUB
#!/bin/sh
echo "apt-get \$*" >> "$work/calls"
for a; do case \$a in *.deb) stat -c '%a' "\$a" >> "$work/calls" ;; esac; done
STUB
    # Knows what Debian has, but nothing for Raspberry Pi OS only.
    cat > "$work/bin/apt-cache" <<'STUB'
#!/bin/sh
case $2 in pi-* | raspi-* | rpicam-*) exit 100 ;; *) echo "Package: $2" ;; esac
STUB
    cat > "$work/bin/dpkg-query" <<STUB
#!/bin/sh
echo "$version"
STUB
    # Only apt may do something, everything else is written down.
    cat > "$work/bin/sudo" <<STUB
#!/bin/sh
echo "sudo \$*" >> "$work/calls"
case \$1 in apt-get | env) exec "\$@" ;; esac
STUB
    # Root is asked less.
    cat > "$work/bin/id" <<'STUB'
#!/bin/sh
case $1 in -u) echo 1000 ;; -un) echo deck ;; *) exec /usr/bin/id "$@" ;; esac
STUB
    # A system with a desktop, and one without.
    mkdir -p "$work/kde/usr/share/wayland-sessions" "$work/kde/etc/systemd/system" "$work/lite/usr/share/wayland-sessions"
    printf '[Desktop Entry]\nName=Plasma (Wayland)\n' > "$work/kde/usr/share/wayland-sessions/plasma.desktop"
    printf '[Desktop Entry]\nName=labwc\n' > "$work/lite/usr/share/wayland-sessions/labwc.desktop"
    ln -s /usr/lib/systemd/system/sddm.service "$work/kde/etc/systemd/system/display-manager.service"
    export PIDECK_ROOT=$work/kde
    chmod +x "$work/bin/"*
    export PATH=$work/bin:$PATH
fi

check() { # text that has to appear, command …
    local wanted=$1 out
    shift
    out=$("$@" 2>&1) || true
    if ! grep -qF -- "$wanted" <<< "$out"; then
        printf 'missing "%s" in:\n%s\n' "$wanted" "$out" >&2
        exit 1
    fi
    echo "ok: $wanted"
}

export LANG=C.UTF-8
unset LC_ALL LC_MESSAGES
if [ "$mode" = --real ]; then
    # The way it is meant to be used: through a pipe.
    bash < install.sh
    check "pideckctl $version" pideckctl --version
    # Without a desktop, so it brings along what is missing.
    check "is installed" bash install.sh --version "v$version" --yes --minimal
    dpkg-query -W sddm pipewire-audio xdg-desktop-portal-gtk
    # Installing them all would take long, they only have to exist.
    apt-get install --simulate --no-install-recommends foot mousepad geany thunar xarchiver qimgv celluloid evince galculator chromium chromium-l10n hunspell-de-de git htop > "$work/programs"
    check "Inst chromium" cat "$work/programs"
    bash install.sh --uninstall --yes
    check "is not installed" bash install.sh --uninstall --yes
    echo "all good"
    exit 0
fi

check "Pi-Deck $version is installed" bash -c 'bash < install.sh'
check "install -y" cat "$work/calls"
check "644" cat "$work/calls"
check "Pi-Deck $version ist installiert" env LANG=de_DE.UTF-8 bash install.sh
check "is installed" bash install.sh --version "$version"
check "No release found" bash install.sh --version 9.9.9
check "Not a version" bash install.sh --version '../../etc'
check "Nothing changed" bash -c 'setsid bash install.sh --uninstall < /dev/null'

# Which desktop, and what is missing.
check "Desktop: Plasma (Wayland)" bash install.sh --check
check "Login screen: SDDM" bash install.sh --check
check "No desktop found" env PIDECK_ROOT="$work/lite" bash install.sh --check
check "mousepad" env PIDECK_ROOT="$work/lite" bash install.sh --check
if PIDECK_ROOT=$work/lite bash install.sh --check --minimal | grep -q mousepad; then
    echo "--minimal still wants programs" >&2
    exit 1
fi
if grep -q "session pideck" "$work/calls"; then
    echo "the desktop was replaced without being asked" >&2
    exit 1
fi
: > "$work/calls"
check "is installed" env PIDECK_ROOT="$work/lite" setsid bash install.sh --yes
for wanted in "sddm" "pipewire-audio" "bluez" "gvfs-backends" "xwayland" "foot" "pideckctl system session pideck" "10-pideck-greeter.conf" "set-default graphical.target"; do
    check "$wanted" cat "$work/calls"
done
# Only Raspberry Pi OS has it, and this is none.
if grep -q '[?]\|pi-bluetooth' "$work/calls"; then
    echo "wants a package that is not there" >&2
    exit 1
fi
if grep -q autologin "$work/calls"; then
    echo "nobody was asked about the password" >&2
    exit 1
fi


# Somebody sits in front of it and presses Enter. The script comes through a
# pipe, so the questions need the terminal.
mkdir -p "$work/lite/etc"
ln -s /usr/share/zoneinfo/Europe/Berlin "$work/lite/etc/localtime"
by_hand() { # question=answer … -- option …
    local questions=()
    while [ "$1" != -- ]; do questions+=("$1"); shift; done
    shift
    PIDECK_ROOT=$work/lite python3 tests/answers.py "${questions[@]}" -- bash -c 'cat install.sh | bash -s -- "$@"' sh "$@"
}
: > "$work/calls"
check "ist installiert" by_hand "auf Deutsch umstellen? [Y/n]=" "So einrichten? [J/n]=" "Programme für den Alltag? [J/n]=" \
    "ohne Passwort starten? [j/N]=" "neu starten? [J/n]=" --
for wanted in "mousepad" "hunspell-de-de" "LANG=de_DE.UTF-8" "session pideck" "set-default graphical.target" "systemctl reboot"; do
    check "$wanted" cat "$work/calls"
done
if grep -q autologin "$work/calls"; then
    echo "Enter should not switch the password off" >&2
    exit 1
fi
: > "$work/calls"
check "is installed" by_hand "umstellen?=n" "Set it up like this? [Y/n]=" "every day too?=n" "without a password after switching on? [y/N]=y" "Restart as soon=n" --
check "autologin on" cat "$work/calls"
if grep -q "mousepad\|reboot\|de_DE" "$work/calls"; then
    echo "does what nobody wanted" >&2
    exit 1
fi
: > "$work/calls"
check "Nothing changed" by_hand "umstellen?=n" "Set it up like this?=n" --
check "Nothing changed" env PIDECK_ROOT="$work/kde" python3 tests/answers.py "settings and history? [y/N]=" -- bash install.sh --uninstall
[ ! -s "$work/calls" ] || { echo "did something after a no" >&2; exit 1; }

calls=$(wc -l < "$work/calls")
printf 'x' >> "$site/latest/download/$file"
check "checksum does not match" bash install.sh
echo "0000  other.deb" > "$site/latest/download/SHA256SUMS"
check "no package for this version" bash install.sh
[ "$(wc -l < "$work/calls")" = "$calls" ] || { echo "apt ran although the check failed" >&2; exit 1; }
echo "all good"
