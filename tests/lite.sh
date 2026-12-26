#!/bin/bash
# Installs Pi-Deck in a fresh virtual Debian without a desktop, the way
# Raspberry Pi OS Lite comes, and looks whether it starts into Pi-Deck.
#
#   tests/lite.sh dist/pideck_*_amd64.deb pictures
#
# Needs qemu-system-x86, genisoimage, python3 and access to /dev/kvm. A virtual
# machine has another graphics card, another kernel and no fan, so this says
# nothing about a real Pi.
set -euo pipefail
cd "$(dirname "$0")/.."

package=$(realpath "$1")
pictures=$(mkdir -p "$2" && realpath "$2")
image=${DEBIAN_IMAGE:-debian-13-generic-amd64.qcow2}
site=https://cloud.debian.org/images/cloud/trixie/latest
work=$(mktemp -d)
password=deckdeck

if [ ! -e "$image" ]; then
    curl -fsSL --retry 3 -o "$image" "$site/$(basename "$image")"
    sum=$(curl -fsSL --retry 3 "$site/SHA512SUMS" | awk -v f="$(basename "$image")" '$2 == f { print $1 }')
    echo "$sum  $image" | sha512sum --check --strict
fi
qemu-img create -q -f qcow2 -b "$(realpath "$image")" -F qcow2 "$work/disk.qcow2" 14G

ssh-keygen -q -t ed25519 -N '' -f "$work/key"
cat > "$work/meta-data" <<< $'instance-id: lite\nlocal-hostname: lite'
cat > "$work/user-data" <<CLOUD
#cloud-config
timezone: Europe/Berlin
ssh_pwauth: false
users:
  - name: deck
    gecos: Deck
    shell: /bin/bash
    # An administrator for polkit too, like on Raspberry Pi OS.
    groups: sudo
    lock_passwd: false
    plain_text_passwd: $password
    sudo: ALL=(ALL) NOPASSWD:ALL
    ssh_authorized_keys: [ "$(cat "$work/key.pub")" ]
runcmd:
  # The way install.sh does it, cloud-init stumbles over it.
  - sed -i 's/^# *\(de_DE.UTF-8 UTF-8\)/\1/' /etc/locale.gen
  - locale-gen
  - update-locale LANG=de_DE.UTF-8
  - systemctl set-default multi-user.target
CLOUD
genisoimage -quiet -output "$work/seed.iso" -volid cidata -joliet -rock "$work/user-data" "$work/meta-data"

# The release as the script expects it.
mkdir -p "$work/site/latest/download"
cp install.sh "$work/site/"
cp "$package" "$work/site/latest/download/"
(cd "$work/site/latest/download" && sha256sum ./*.deb | sed 's# \./# #' > SHA256SUMS)
python3 -m http.server --bind 127.0.0.1 --directory "$work/site" 8642 > "$work/site.log" 2>&1 &
site_server=$!

qemu-system-x86_64 -enable-kvm -cpu host -smp 2 -m 4096 \
    -drive "file=$work/disk.qcow2,if=virtio" -drive "file=$work/seed.iso,media=cdrom" \
    -netdev user,id=n,hostfwd=tcp:127.0.0.1:2242-:22,hostfwd=tcp:127.0.0.1:8475-:8475,hostfwd=tcp:127.0.0.1:8476-:8476 -device virtio-net,netdev=n \
    -vga none -device virtio-vga,xres=1024,yres=600 -device virtio-tablet -device virtio-keyboard \
    -audiodev none,id=a -device intel-hda -device hda-duplex,audiodev=a \
    -display none -serial "file:$pictures/serial.log" -qmp "unix:$work/qmp,server,nowait" &
machine=$!
trap 'kill $machine $site_server 2>/dev/null || true' EXIT

in_deck() {
    ssh -q -i "$work/key" -p 2242 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null \
        -o ConnectTimeout=5 deck@127.0.0.1 "$@"
}
wait_for() { # seconds, command in the machine
    local until=$((SECONDS + $1))
    shift
    until in_deck "$@" >/dev/null 2>&1; do
        [ $SECONDS -lt $until ] || { echo "waited in vain for: $*" >&2; return 1; }
        sleep 2
    done
}
qmp() { python3 tests/qmp.py "$work/qmp" "$@"; }
# For the log, where a picture is quicker to get at than in an archive.
small() {
    echo "   picture $1: $(convert "$pictures/$1.png" -resize 512x -quality 45 jpg:- | base64 -w0)"
}
# Takes a picture and reads what is written on it.
look() { # name, words that have to be there …
    local name=$1 word text missing
    shift
    # Letters get lost now and then while they are read, and so do pictures that
    # were taken a moment too early.
    for size in 300 250 400; do
        qmp shot "$pictures/$name.png"
        convert "$pictures/$name.png" -resize "$size%" -colorspace gray "$work/large.png"
        text=$(tesseract "$work/large.png" - -l deu+eng --psm 11 2>/dev/null | sed '/^[[:space:]]*$/d')
        printf '   | %s\n' "${text//$'\n'/$'\n'   | }"
        missing=""
        for word in "$@"; do
            grep -qi -- "$word" <<< "$text" || missing=$word
        done
        [ -n "$missing" ] || break
        echo "   there is no \"$missing\" on the picture $name"
        sleep 2
    done
    echo "   colours: $(convert "$pictures/$name.png" -resize 64x38! -colors 5 -format '%c' histogram:info: | sort -rn | sed 's/.*#\([0-9A-F]*\).*/\1/' | tr '\n' ' ')"
    [ -z "$missing" ] && return 0
    small "$name"
    in_deck "uptime; ps -eo pcpu,stat,etime,args --sort=-pcpu | head -n 12; journalctl --user -b --no-pager | tail -n 40; sudo dmesg | tail -n 5" 2>&1 | cut -c1-220 || true
    echo "there is no \"$missing\" on the picture $name" >&2
    return 1
}
restart() {
    in_deck sudo systemctl reboot || true
    sleep 8
    wait_for 180 true
}
collect() {
    in_deck "sudo journalctl -b --no-pager" > "$pictures/$1.log" 2>&1 || true
}
trap 'collect last; kill $machine $site_server 2>/dev/null || true' ERR

echo "== the machine starts"
wait_for 240 test -e /var/lib/cloud/instance/boot-finished || { tail -n 40 "$pictures/serial.log"; exit 1; }
in_deck "cloud-init status --long; locale; ls -l /etc/default/locale /etc/locale.conf" || true
in_deck "locale | grep -q LANG=de_DE.UTF-8"
in_deck "sudo sh -c 'printf \"WLR_RENDERER_ALLOW_SOFTWARE=1\nWLR_NO_HARDWARE_CURSORS=1\n\" >> /etc/environment'"

echo "== the script"
# The way README says it, with somebody who presses Enter whenever there is a
# question to be seen.
python3 tests/answers.py "So einrichten?=" "Programme für den Alltag?=" "ohne Passwort starten?=" "neu starten?=n" -- \
    ssh -tt -q -i "$work/key" -p 2242 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null deck@127.0.0.1 \
    "curl -fsSL http://10.0.2.2:8642/install.sh | PIDECK_ARCH=amd64 PIDECK_DOWNLOAD=http://10.0.2.2:8642 bash" 2>&1 | tr -d '\r' | tee "$pictures/install.log" | grep -v '^\(Get\|Selecting\|Preparing\|Unpacking\|Setting\|Processing\):\?'
in_deck "systemctl get-default; cat /etc/sddm.conf.d/*.conf; sudo pideckctl system" | tee "$pictures/state.txt"
grep -qx graphical.target "$pictures/state.txt"
in_deck "dpkg-query -W xwayland bluez libspa-0.2-bluetooth gvfs-backends exfatprogs avahi-daemon thunar geany mousepad chromium"

echo "== another language, keyboard and country, and back"
undo() { in_deck "sudo pideckctl undo $(sed -n 's/.*pideckctl undo \([0-9]*\).*/\1/p' <<< "$1" | tail -n 1)"; }
entry=$(in_deck "sudo pideckctl system language fr_FR.UTF-8")
in_deck "cat /etc/default/locale; locale -a" | tee "$pictures/locale.txt" | grep -x LANG=fr_FR.UTF-8
grep -qi '^fr_FR.utf-\?8$' "$pictures/locale.txt"
undo "$entry"
in_deck "cat /etc/default/locale" | grep -x LANG=de_DE.UTF-8
layout() { in_deck "grep ^XKB /etc/default/keyboard" | tr '\n' ' '; }
before=$(layout)
entry=$(in_deck "sudo pideckctl system keyboard us/altgr-intl")
layout | grep 'XKBLAYOUT="us".*XKBVARIANT="altgr-intl"'
undo "$entry"
echo "   before $before, now $(layout)"
in_deck "grep ^XKBLAYOUT /etc/default/keyboard" | grep "$(grep -o 'XKBLAYOUT="[a-z,]*"' <<< "$before")"
# A Wi-Fi that only exists in the kernel, if this one has it.
if in_deck "sudo modprobe mac80211_hwsim radios=1 && sleep 3 && ls -d /sys/class/net/*/phy80211"; then
    in_deck "sudo pideckctl system wifi-country DE; cat /etc/modprobe.d/90-pideck-wifi.conf; sleep 2; sudo iw reg get | head -n 3; sudo rfkill" | tee "$pictures/country.txt"
    grep -q regdom=DE "$pictures/country.txt"
    if ! grep -q 'country DE' "$pictures/country.txt"; then
        in_deck "sudo journalctl -u pideckd -n 4 --no-pager; sudo dmesg | grep -iE 'cfg80211|regulatory' | tail -n 5; ls -l /lib/firmware/regulatory.db*"
        in_deck "sudo iw reg set DE; echo \"ends with \$?\"; sleep 2; sudo iw reg get | head -n 3"
    fi
    # What counts is that the kernel knows it after a new start.
    in_deck "sudo modprobe -r mac80211_hwsim; sudo modprobe -r mac80211 cfg80211; sudo modprobe mac80211_hwsim radios=1; sleep 4; sudo iw reg get | head -n 3" | tee "$pictures/country.txt"
    grep -q 'country DE' "$pictures/country.txt"
    in_deck "sudo modprobe -r mac80211_hwsim"
fi

echo "== the login screen"
restart
wait_for 90 "pgrep -f sddm-greeter"
sleep 12
collect greeter
in_deck "ps -eo user,args | grep -E 'sddm|labwc|Xorg' | grep -v grep" | tee "$pictures/greeter.txt"
# The session that is chosen, and the month in the language of the system.
look greeter Pi-Deck "$(in_deck "date +%B")" || { grep -iE 'sddm|labwc|greeter' "$pictures/greeter.log" | tail -n 40; exit 1; }
grep -q 'labwc.*greeter' "$pictures/greeter.txt"

echo "== logging in"
qmp text "$password"
qmp key ret
wait_for 60 "pgrep -u deck -f pideck-shell" || { collect session; grep -iE 'sddm|labwc|pideck' "$pictures/session.log" | tail -n 40; exit 1; }
sleep 20
# Letters on coloured buttons are not recognised.
look session Hallo Willkommen Programme Fertig
in_deck "sudo pideckctl selftest" | tee "$pictures/selftest.txt" || true

echo "== without a password"
in_deck "sudo pideckctl system autologin on"
in_deck "mkdir -p ~/.config/pideck && printf '[General]\nsetup-done=true\nseen-version=99.0.0\n' > ~/.config/pideck/shell.ini"
restart
wait_for 90 "pgrep -u deck -f pideck-shell"
sleep 15
collect autologin
look autologin Programme Dateien
# Programs that only know X11, such as those for Windows.
in_deck "ls /tmp/.X11-unix/X0"

echo "== a program and the way back"
in_session() { in_deck "export XDG_RUNTIME_DIR=/run/user/\$(id -u) WAYLAND_DISPLAY=wayland-0; export DBUS_SESSION_BUS_ADDRESS=unix:path=\$XDG_RUNTIME_DIR/bus XDG_CONFIG_DIRS=\$XDG_RUNTIME_DIR/pideck/xdg:/etc/xdg; $*"; }
in_session "nohup mousepad >/dev/null 2>&1 &"
sleep 8
look program Datei
# Programs with GTK 3 have to follow the dark look.
light=$(convert "$pictures/program.png" -colorspace gray -resize 1x1! -format '%[fx:int(100*u)]' info:)
echo "   brightness of the program: $light %"
[ "$light" -lt 40 ]
# With the keys of a real keyboard, the way the compositor sees them.
qmp key meta_l a
sleep 4
look menu Schnellmen Mousepad
in_session "ls -l \$XDG_RUNTIME_DIR/pideck/windows" | grep ppm
qmp key meta_l a
sleep 2
in_session "nohup foot sh -c 'echo; echo Zweites; sleep 600' >/dev/null 2>&1 &"
sleep 5
look second Zweite
# An emoji by its name, straight into the program in front.
in_session "nohup foot --title=Zeichen sh -c 'cat > /tmp/signs.txt' >/dev/null 2>&1 &"
sleep 5
qmp key meta_l dot
sleep 3
qmp text einhorn
sleep 2
look signs Einhorn Gruppe
qmp key ret
sleep 3
qmp key ret
sleep 1
in_deck "cat /tmp/signs.txt; grep -q 🦄 /tmp/signs.txt"
in_deck "pkill -x cat"
sleep 3
# The box was part of Pi-Deck, so that may be what lies below. The key leads to
# the program from there.
for _ in 1 2 3; do
    qmp shot "$pictures/closed.png"
    ground=$(convert "$pictures/closed.png" -format '%[hex:p{700,130}]' info:)
    echo "   below lies $ground"
    [ "$ground" != 141413 ] || break
    qmp key meta_l
    sleep 3
done
look terminal Zweite
# The handle at the edge, held long enough to lead to the program before.
qmp hold 0.995 0.5 0.8
sleep 2
look before Datei Bearbeiten
qmp hold 0.995 0.5 0.8
sleep 2
look again Zweite
qmp hold 0.995 0.5 0.1
sleep 4
look tapped Schnellmen
qmp key esc
sleep 2
qmp key meta_l right
sleep 3
# The terminal goes to the right and stays active. The letters of a program
# that is not active are too pale to be read, its ground has to do.
look halves
sides() { # name
    local left right
    # Everything is drawn without a graphics card here, so a change may take a
    # few seconds until it can be seen.
    for _ in $(seq 10); do
        left=$(convert "$pictures/$1.png" -format '%[hex:p{100,480}]' info:)
        right=$(convert "$pictures/$1.png" -format '%[hex:p{924,480}]' info:)
        echo "   left $left, right $right"
        if [ "$right" = 141413 ] && [ "$left" != 141413 ]; then
            return 0
        fi
        sleep 1
        qmp shot "$pictures/$1.png"
    done
    small "$1"
    echo "they do not share the screen: $1" >&2
    return 1
}
sides halves
# Mousepad needs more than half of 1024 pixels. Twice more gives it 60 %.
qmp key meta_l right
sleep 1
qmp key meta_l right
sleep 3
look shares Zweite
sides shares
qmp key meta_l d
sleep 4
look today Wecker
qmp key esc
sleep 2
qmp shot "$pictures/back.png"
sides back
look back Zweite
# Groups of windows, with the real keys.
qmp key ctrl alt right
sleep 3
look workspace Schnellmen
qmp key ctrl alt left
sleep 3
qmp shot "$pictures/again.png"
sides again
qmp key meta_l tab
sleep 3
look workspaces Arbeitsfl Neue
qmp key esc
sleep 3
# The bar begins with the number of the workspace in the colour of Pi-Deck.
bar() { # the colour that is there, or not
    local now=
    qmp key meta_l spc
    sleep 3
    qmp text leiste
    sleep 2
    qmp key ret
    for _ in $(seq 10); do
        sleep 1
        qmp shot "$pictures/bar.png"
        now=$(convert "$pictures/bar.png" -format '%[hex:p{14,10}]' info:)
        [ "$1" = there ] && [ "$now" = E8703A ] && return 0
        [ "$1" = gone ] && [ "$now" != E8703A ] && return 0
    done
    small bar
    echo "the bar should be $1, but the colour is $now" >&2
    return 1
}
bar there
bar gone
in_session "gsettings get org.gnome.desktop.interface color-scheme" | grep prefer-dark

echo "== a controller"
in_deck "sudo DEBIAN_FRONTEND=noninteractive apt-get install -y python3-evdev >/dev/null 2>&1; sudo modprobe uinput"
scp -q -i "$work/key" -P 2242 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null tests/controller.py deck@127.0.0.1:
in_deck "sudo python3 controller.py" || { collect controller; grep -iE 'controller|uinput|mapping' "$pictures/controller.log" | tail -n 20; exit 1; }
look guide Schnellmen
qmp key esc
sleep 2

echo "== somebody else uses the address of the deck"
scp -q -i "$work/key" -P 2242 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null tests/address.sh deck@127.0.0.1:
in_deck "sudo DEBIAN_FRONTEND=noninteractive apt-get install -y dnsmasq-base iputils-arping >/dev/null 2>&1; sudo ./address.sh /usr/lib/NetworkManager/conf.d/90-pideck-address.conf"

echo "== the deck in a browser"
in_deck "command -v wayvnc wtype; sudo DEBIAN_FRONTEND=noninteractive apt-get install -y wl-clipboard >/dev/null 2>&1"
# A picture of the screen gets into the clipboard as one.
qmp key meta_l shift p
sleep 5
look sketch Fertig Stift
qmp key ret
sleep 4
in_session "timeout 10 wl-paste --list-types" | tee /dev/stderr | grep -q image/png
in_session "timeout 10 wl-paste --type image/png | head -c 4 | grep -q PNG"
qmp key meta_l spc
sleep 3
# Y and Z have changed places.
qmp text fernyugriff
sleep 2
qmp key ret
sleep 3
# The switch has the focus.
qmp key ret
sleep 5
look remote Fernzugriff Browser
link=$(zbarimg -q --raw "$pictures/remote.png")
scp -q -i "$work/key" -P 2242 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null tests/hands.py deck@127.0.0.1:
python3 tests/remote.py "$link" "$pictures" ssh -q -i "$work/key" -p 2242 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null deck@127.0.0.1 \
    || { collect remote; grep -iE 'wayvnc|remote|pideck-session' "$pictures/remote.log" | tail -n 30; small remote; exit 1; }
# Nothing is left running when nobody looks.
sleep 25
in_deck "! pgrep -a wayvnc"
qmp key meta_l
sleep 2

echo "== all programs of Debian and Flathub"
in_deck "dpkg-query -W appstream apt-config-icons"
# The search offers it for whatever it does not know.
qmp key meta_l spc
sleep 3
qmp text featherpad
sleep 3
look asked featherpad
qmp key ret
# The lists with the descriptions come by themselves the first time.
wait_for 240 "ls /var/lib/apt/lists/*dep11* && ls /var/lib/swcatalog/yaml/*.gz"
sleep 25
look found FeatherPad
qmp key ret
sleep 1
qmp key ret
sleep 8
look sheet FeatherPad Debian
qmp key ret
sleep 4
# Whoever installs something has to be an administrator.
look password Passwort
qmp text "$password"
qmp key ret
wait_for 240 "dpkg-query -W -f '\${db:Status-Status}' featherpad | grep -qx installed"
sleep 8
look installed Entfernen
qmp key ret
wait_for 30 "pgrep -x featherpad"
in_deck "pkill -x featherpad"
sleep 3
in_deck "sudo pideckctl journal | head -n 3" | tee "$pictures/store.txt"
grep -qi 'featherpad' "$pictures/store.txt"
in_deck "sudo pideckctl undo $(awk '/[Ff]eatherpad/ { print $1; exit }' "$pictures/store.txt")"
wait_for 120 "! dpkg-query -W -f '\${db:Status-Status}' featherpad | grep -qx installed"
# Names are names and nothing else.
in_deck "! sudo pideckctl app install 'apt:featherpa.'; ! sudo pideckctl app install apt:featherpad-; ! dpkg-query -W -f '\${db:Status-Status}' featherpad | grep -qx installed"
in_deck "sudo pideckctl app install flatpak:org.example.Nothing 2>&1 | tail -n 2; command -v flatpak"
qmp key esc
sleep 1
qmp key esc
sleep 1
qmp key esc
sleep 2
# What Flathub has to say, and pictures from both.
qmp key meta_l spc
sleep 3
qmp text entdecken
sleep 2
qmp key ret
sleep 25
look discover Gerade gefragt

echo "== a phone comes along"
page() { curl -fsS -m 6 http://127.0.0.1:8475/ 2>/dev/null; }
qmp key meta_l spc
sleep 3
# The machine has a German keyboard, where Z and Y have changed places.
qmp text handz
sleep 2
qmp key ret
sleep 4
look exchange Handy
qmp key ret
sleep 3
look exchanging Kamera
page | grep -q Pi-Deck
# Both firewalls Debian has keep everybody out who is not asked in.
in_deck "sudo DEBIAN_FRONTEND=noninteractive apt-get install -y ufw >/dev/null 2>&1; sudo ufw allow 22/tcp; sudo ufw --force enable"
! page || { echo "ufw does not block, so this proves nothing" >&2; exit 1; }
in_deck "sudo pideckctl system tweak phone-door on"
page | grep -q Pi-Deck
in_deck "sudo pideckctl system tweak phone-door off"
! page || { echo "the door stayed open" >&2; exit 1; }
in_deck "sudo ufw --force disable; sudo DEBIAN_FRONTEND=noninteractive apt-get install -y firewalld >/dev/null 2>&1; sudo systemctl start firewalld; sudo firewall-cmd --state"
sleep 2
! page || { echo "firewalld does not block, so this proves nothing" >&2; exit 1; }
in_deck "sudo pideckctl system tweak phone-door on"
page | grep -q Pi-Deck
in_deck "sudo systemctl disable --now firewalld >/dev/null 2>&1"

echo "== programs of KDE find the others"
in_deck "sudo DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends kde-cli-tools libkf6service-bin 2>&1" | tail -n 3
# Without our menu, KDE would not know a single one.
menu() { in_session "$* QT_QPA_PLATFORM=offscreen kbuildsycoca6 --menutest 2>&1" > "$pictures/menu.txt" || true; grep -ci mousepad "$pictures/menu.txt" || true; }
found=$(menu) without=$(menu XDG_CONFIG_DIRS=/etc/xdg)
echo "   with our menu $found, without $without"
[ "$found" -gt 0 ] || { head -n 20 "$pictures/menu.txt"; exit 1; }
[ "$without" = 0 ]
# There are other editors too, Pi-Deck proposes this one.
in_deck "cat /run/user/1000/pideck/xdg/mimeapps.list" | tee "$pictures/mimeapps.txt" | head -n 12
grep -q '^text/plain=org.xfce.mousepad.desktop' "$pictures/mimeapps.txt"
in_session "pkill mousepad; echo Hallo > ~/Notiz.txt; QT_QPA_PLATFORM=offscreen timeout 20 kde-open ~/Notiz.txt 2>&1; sleep 5; pgrep -a mousepad" | tee "$pictures/kde-open.txt"
grep -q Notiz.txt "$pictures/kde-open.txt"

echo "== an installation that is cut off"
in_deck "sudo sh -c 'pideckctl app install vlc > /tmp/vlc.log 2>&1 &'"
wait_for 60 "systemd-inhibit --list --no-pager | grep -q 'Programs are being'"
# Would restart the machine if nobody kept it from doing so.
in_deck "systemctl --no-ask-password --check-inhibitors=yes reboot 2>&1" | tee "$pictures/inhibit.txt" || true
grep -qi inhibit "$pictures/inhibit.txt"
wait_for 300 "! systemctl is-active --quiet pideck-packages && dpkg-query -W -f '\${db:Status-Status}' vlc | grep -qx installed"
# Scripts of packages may say something while they work.
in_deck "cat /tmp/vlc.log | tr '\r' '\n' | tail -n 1; ! dpkg --audit | grep ."
# The way a deck looks that has lost its power: unpacked, and what it needs is
# not there. From then on, apt refuses everything.
in_deck "cd /tmp && apt-get download -qq fortunes 2>/dev/null; sudo dpkg --unpack fortunes_*.deb >/dev/null; ! sudo apt-get --simulate install >/dev/null 2>&1"
in_deck "sudo pideckctl app install btop 2>&1" | tee "$pictures/broken.txt" || true
grep -q 'left unfinished.*fortune' "$pictures/broken.txt"
in_deck "sudo pideckctl system repair" | tee "$pictures/repair.txt"
grep -q 'fortune-mod' "$pictures/repair.txt"
in_deck "sudo pideckctl system repair --yes" | tail -n 1
in_deck "sudo dpkg --audit; sudo apt-get check -qq && dpkg-query -W fortune-mod"
in_deck "sudo pideckctl app install btop | tail -n 1; dpkg-query -W btop"
# What only has to be finished happens by itself after the next start.
in_deck "cd /tmp && apt-get download -qq sl 2>/dev/null; sudo dpkg --unpack sl_*.deb >/dev/null; dpkg-query -W -f '\${db:Status-Status}\n' sl; sudo systemctl restart pideckd"
wait_for 90 "dpkg-query -W -f '\${db:Status-Status}' sl | grep -qx installed"
in_deck "sudo pideckctl journal | head -n 5" || true

echo "== what the self test says"
in_deck "sudo pideckctl selftest" | tee "$pictures/selftest-end.txt" || true
grep -E 'Uhrzeit.*Europe/Berlin' "$pictures/selftest-end.txt"
in_deck "sudo pideckctl system tweak" | tee "$pictures/tweaks.txt" | grep '^internet-time'
in_deck "sudo pideckctl system tweak internet-time off; sleep 2; timedatectl show --property=NTP; sudo pideckctl system tweak internet-time on; sleep 2; timedatectl show --property=NTP" | tee "$pictures/time.txt"
grep -qx NTP=no "$pictures/time.txt"
grep -qx NTP=yes "$pictures/time.txt"
if grep -qiE '(Zusatzpakete|Extra packages).*(xwayland|bluez|spa)' "$pictures/selftest-end.txt"; then exit 1; fi

echo "== and away again"
in_deck "curl -fsSL http://10.0.2.2:8642/install.sh | PIDECK_ARCH=amd64 bash -s -- --uninstall --yes" | tail -n 5
[ "$(in_deck systemctl get-default)" = multi-user.target ]
in_deck "ls /etc/sddm.conf.d" | tee "$pictures/left.txt"
[ ! -s "$pictures/left.txt" ] || { echo "something is left" >&2; exit 1; }
echo "all good"
