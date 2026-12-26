#!/usr/bin/env bash
# Installs Pi-Deck on a Raspberry Pi 5 with Debian 13 or Raspberry Pi OS "Trixie".
#
#   curl -fsSL https://raw.githubusercontent.com/Screase3D/Pi-Deck-Companion/main/install.sh | bash
#
# Options (after "bash -s --" when piped):
#   --version 0.3.0   a certain version instead of the newest one
#   --check           only say what is here and what would be installed
#   --minimal         on a system without a desktop: no programs besides Pi-Deck
#   --uninstall       remove Pi-Deck, the kernel controls the fan again
#   --yes             ask nothing
#
# The script looks which desktop and which login screen there are. With a
# desktop it only adds the package. On Raspberry Pi OS Lite, where there is
# none, it also installs what a desktop would bring along: a login screen,
# sound, Bluetooth, camera, USB drives and network folders, file dialogs, fonts
# and programs for every day. Whatever is already there stays as it is.
#
# It downloads the package of the newest release, compares its checksum and
# hands it to apt. It needs root only for the system and asks for the password
# itself, so do not start it with sudo.
#
# For tests: PIDECK_DOWNLOAD can point to a mirror with the layout of a GitHub
# release, PIDECK_ARCH allows another architecture, PIDECK_ROOT is where the
# script looks for desktops.
# shellcheck disable=SC1111 # German quotation marks
set -euo pipefail

readonly REPO="Screase3D/Pi-Deck-Companion"
readonly wanted_arch=${PIDECK_ARCH:-arm64}
readonly root=${PIDECK_ROOT:-}
# Says that Pi-Deck is the only interface here, and what started before.
readonly NOTE=$root/var/lib/pideck/without-desktop

case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in
    de*) german=1 ;;
    *) german= ;;
esac
say() { if [ -n "$german" ]; then printf '%s\n' "$1"; else printf '%s\n' "$2"; fi; }

if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
    bold=$'\e[1m' orange=$'\e[38;5;209m' red=$'\e[31m' plain=$'\e[0m'
else
    bold='' orange='' red='' plain=''
fi
step() { printf '%s//%s %s\n' "$orange" "$plain" "$(say "$1" "$2")"; }
warn() { printf '%s!%s  %s\n' "$orange" "$plain" "$(say "$1" "$2")" >&2; }
fail() { printf '%sx%s  %s\n' "$red" "$plain" "$(say "$1" "$2")" >&2; exit 1; }

have_terminal() { { : < /dev/tty; } 2>/dev/null; }

# Question and answer go through the terminal, because the script itself may
# arrive through standard input. Nobody there means no.
ask() { # what Enter means, choices, German, English
    [ -z "$yes" ] || return 0
    have_terminal || return 1
    local answer=''
    printf '   %s %s ' "$(say "$3" "$4")" "$2" > /dev/tty
    read -r answer < /dev/tty || answer=n
    case "${answer:-$1}" in [jJyY]*) return 0 ;; *) return 1 ;; esac
}
# Enter says no.
confirm() { ask n "$(say '[j/N]' '[y/N]')" "$@"; }
# Enter says yes, for what the script was started for.
offer() { ask y "$(say '[J/n]' '[Y/n]')" "$@"; }

as_root() {
    if [ "$(id -u)" -eq 0 ] && [ -z "$root" ]; then
        "$@"
    elif command -v sudo >/dev/null; then
        sudo "$@"
    else
        fail "Zum Installieren fehlt sudo." "Installing needs sudo."
    fi
}

check_system() {
    command -v apt-get >/dev/null || fail "Pi-Deck braucht Debian oder Raspberry Pi OS." "Pi-Deck needs Debian or Raspberry Pi OS."
    arch=$(dpkg --print-architecture)
    [ "$arch" = "$wanted_arch" ] || fail "Pi-Deck gibt es nur für 64-Bit-ARM, hier läuft $arch." "Pi-Deck only exists for 64-bit ARM, this is $arch."

    local id='' version_id='' name=''
    # shellcheck disable=SC1091
    . /etc/os-release
    id=${ID:-} version_id=${VERSION_ID:-0} name=${PRETTY_NAME:-}
    if [ "$id" = debian ] || [ "$id" = raspbian ]; then
        [ "${version_id%%.*}" -ge 13 ] 2>/dev/null \
            || fail "Pi-Deck braucht Debian 13 „Trixie“, hier läuft $name." "Pi-Deck needs Debian 13 \"Trixie\", this is $name."
    else
        warn "Getestet ist nur Debian 13, hier läuft $name." "Only Debian 13 is tested, this is $name."
    fi

    local model=''
    [ -r /proc/device-tree/model ] && model=$(tr -d '\0' < /proc/device-tree/model)
    case "$model" in
        *"Pi 5"* | *"Compute Module 5"*) step "$model gefunden." "Found a $model." ;;
        *) warn "Das ist kein Raspberry Pi 5. Lüfter, Takt und Strom lassen sich vermutlich nicht steuern." \
            "This is not a Raspberry Pi 5. Fan, clock and power probably cannot be controlled." ;;
    esac
}

# --------------------------------------------------------- what is here

# Whether one of these packages is installed.
have() {
    dpkg-query -W -f '${db:Status-Status}\n' "$@" 2>/dev/null | grep -qx installed
}

# Names of the desktops the login screen offers. Pi-Deck is none, and labwc
# comes along with it.
find_desktops() {
    local file
    for file in "$root"/usr/share/wayland-sessions/*.desktop "$root"/usr/share/xsessions/*.desktop; do
        [ -e "$file" ] || continue
        case "${file##*/}" in pideck.desktop | labwc.desktop | lightdm-xsession.desktop) continue ;; esac
        grep -qE '^(Hidden|NoDisplay)=true' "$file" && continue
        sed -n 's/^Name=//p' "$file" | head -n 1
    done | sort -u
}

# The login screen that starts with the system, otherwise one that is there.
find_login() {
    local unit name
    unit=$(readlink "$root/etc/systemd/system/display-manager.service" 2>/dev/null) || unit=
    unit=${unit##*/}
    if [ -n "$unit" ]; then
        echo "${unit%.service}"
        return
    fi
    for name in sddm lightdm gdm3 greetd lxdm; do
        if have "$name"; then echo "$name"; return; fi
    done
}

login_name() {
    case "$1" in
        sddm) echo SDDM ;;
        lightdm) echo LightDM ;;
        gdm | gdm3) echo GDM ;;
        *) echo "$1" ;;
    esac
}

# Adds a package unless one that does the same is there already.
need() { # package, instead …
    have "$@" || extra+=("$1")
}

# The same for packages only Raspberry Pi OS has.
maybe() { # package, instead …
    have "$@" || extra+=("$1?")
}

# Takes those out that apt does not know here. Needs fresh package lists.
only_known() { # package …
    local name
    for name; do
        case "$name" in
            '') ;;
            *'?') ! apt-cache show "${name%?}" 2>/dev/null | grep -q '^Package:' || echo "${name%?}" ;;
            *) echo "$name" ;;
        esac
    done
}

look_around() {
    mapfile -t desktops < <(find_desktops)
    login=$(find_login)
    extra=() programs=()
    local list=''
    [ ${#desktops[@]} -eq 0 ] || list=$(printf ', %s' "${desktops[@]}") && list=${list#, }

    if [ -n "$list" ]; then
        step "Desktop: $list" "Desktop: $list"
    else
        step "Kein Desktop gefunden, Pi-Deck wird die Oberfläche." "No desktop found, Pi-Deck becomes the interface."
    fi
    if [ -n "$login" ]; then
        step "Anmeldebildschirm: $(login_name "$login")" "Login screen: $(login_name "$login")"
    else
        step "Kein Anmeldebildschirm gefunden, SDDM kommt dazu." "No login screen found, SDDM will be added."
        extra+=(sddm)
    fi

    # What every interface needs, a desktop usually has it.
    need pipewire-audio pipewire-pulse pulseaudio
    need xdg-desktop-portal-gtk xdg-desktop-portal-kde xdg-desktop-portal-gnome xdg-desktop-portal-lxqt
    need network-manager
    # A Pi has no battery for its clock.
    need systemd-timesyncd chrony ntpsec ntp openntpd
    need xdg-utils
    need xdg-user-dirs
    need fonts-noto-color-emoji
    [ ${#desktops[@]} -eq 0 ] || return 0

    # The screen, also for programs that only know X11.
    need mesa-vulkan-drivers
    need libgl1-mesa-dri
    need xwayland
    # The screen in a browser, and text from a phone.
    need wayvnc
    need wtype
    need rtkit
    need plymouth
    # Language, keyboard and the rules for the radio.
    need locales
    need keyboard-configuration
    need console-setup
    need iw
    need rfkill
    need wireless-regdb
    maybe raspi-config
    maybe raspi-utils raspi-utils-core
    # Controllers, headphones and keyboards.
    need bluez
    need libspa-0.2-bluetooth
    maybe pi-bluetooth
    # The camera, for programs of its own and for the browser.
    maybe rpicam-apps rpicam-apps-lite
    maybe pipewire-libcamera
    need v4l-utils
    # USB drives of all kinds, and folders of a NAS.
    need udisks2
    need gvfs
    need gvfs-backends
    need gvfs-fuse
    need exfatprogs
    need ntfs-3g
    need dosfstools
    need cifs-utils
    need avahi-daemon
    need libnss-mdns
    need wireguard-tools
    need zip
    need unzip
    need 7zip p7zip-full
    need adwaita-icon-theme breeze-icon-theme papirus-icon-theme
    need fonts-inter
    need fonts-jetbrains-mono
    need fonts-dejavu-core fonts-noto-core
    need fonts-noto-color-emoji
    [ -z "$minimal" ] || return 0

    # Terminal, texts, code, files, pictures, films, PDF, numbers and the web.
    local before=("${extra[@]}")
    extra=()
    need foot konsole gnome-terminal lxterminal xfce4-terminal kitty alacritty
    need mousepad kate kwrite gedit gnome-text-editor featherpad geany
    need geany kate codium code
    need thunar dolphin nautilus nemo pcmanfm pcmanfm-qt
    need xarchiver ark file-roller engrampa
    need qimgv gwenview eog loupe ristretto
    need celluloid vlc mpv haruna
    need evince okular atril papers qpdfview
    need galculator kcalc gnome-calculator qalculate-gtk
    need chromium chromium-browser firefox-esr firefox google-chrome-stable
    need git
    need htop btop
    programs=("${extra[@]}")
    extra=("${before[@]}")
}

show_plan() {
    if [ ${#extra[@]} -gt 0 ]; then
        step "Dazu kommen:" "These are added:"
        printf '%s\n' "${extra[*]//\?/}" | fold -s -w 70 | sed 's/^/   /'
    fi
    if [ ${#programs[@]} -gt 0 ]; then
        step "Programme für den Alltag:" "Programs for every day:"
        printf '%s\n' "${programs[*]}" | fold -s -w 70 | sed 's/^/   /'
    fi
}

fetch() { # address, file
    if command -v curl >/dev/null; then
        curl -fsSL --proto '=https,http' --retry 3 -o "$2" "$1"
    elif command -v wget >/dev/null; then
        wget -q --tries=3 -O "$2" "$1"
    else
        fail "Es fehlt curl oder wget." "curl or wget is missing."
    fi
}

download() { # directory
    local base=${PIDECK_DOWNLOAD:-https://github.com/$REPO/releases}
    if [ -n "$version" ]; then base=$base/download/v$version; else base=$base/latest/download; fi

    if fetch "$base/SHA256SUMS" "$1/SHA256SUMS" 2>/dev/null; then
        package=$(awk '$2 ~ /^\*?pideck_[0-9][0-9A-Za-z.~-]*_'"$wanted_arch"'\.deb$/ { sub(/^\*/, "", $2); print $2; exit }' "$1/SHA256SUMS")
        [ -n "$package" ] || fail "Zu dieser Version gibt es kein Paket." "There is no package for this version."
        step "Lade $package" "Downloading $package"
        fetch "$base/$package" "$1/$package" || fail "Der Download ist abgebrochen." "The download broke off."
    elif [ -z "${PIDECK_DOWNLOAD:-}" ] && command -v gh >/dev/null && gh auth status >/dev/null 2>&1; then
        # A private repository is only visible to somebody who is signed in.
        step "Lade über deine GitHub-Anmeldung" "Downloading with your GitHub login"
        gh release download ${version:+"v$version"} --repo "$REPO" --dir "$1" --pattern "pideck_*_$wanted_arch.deb" --pattern SHA256SUMS \
            || fail "Es gibt noch kein Release." "There is no release yet."
        package=$(cd "$1" && ls pideck_*_"$wanted_arch".deb)
    else
        fail "Kein Release gefunden. Ist das Netz verbunden? Ist das Repo öffentlich, oder bist du mit gh angemeldet?" \
            "No release found. Is the network connected? Is the repository public, or are you signed in with gh?"
    fi
}

verify() { # directory
    step "Prüfe die Prüfsumme" "Comparing the checksum"
    (cd "$1" && grep -E "[ *]${package//./\\.}\$" SHA256SUMS | sha256sum --check --status --strict) \
        || fail "Die Prüfsumme stimmt nicht. Es wurde nichts installiert." "The checksum does not match. Nothing was installed."
    [ "$(dpkg-deb --field "$1/$package" Package)" = pideck ] \
        || fail "Das ist nicht das Paket pideck." "This is not the package pideck."
}

# What comes along with Pi-Deck may leave with it. apt keeps it as long as
# Pi-Deck is there, because the package suggests it.
add_parts() {
    mapfile -t extra < <(only_known "${extra[@]}")
    [ ${#extra[@]} -gt 0 ] || return 0
    if [ -z "$login" ]; then
        # Should not take over the screen in the middle of all this.
        as_root systemctl mask --runtime sddm.service >/dev/null 2>&1 || true
    fi
    step "Installiere, was ein Desktop mitbringen würde" "Installing what a desktop would bring along"
    as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${extra[@]}" \
        || fail "apt konnte nicht alles installieren. Pi-Deck fehlt noch." "apt could not install everything. Pi-Deck is still missing."
    as_root apt-mark auto "${extra[@]}" >/dev/null || true
}

add_programs() {
    [ ${#programs[@]} -gt 0 ] || return 0
    # Without them they would speak English and mark every word as wrong.
    if [ -n "$german" ]; then
        programs+=(hunspell-de-de)
        case " ${programs[*]} " in *" chromium "*) programs+=(chromium-l10n) ;; esac
    fi
    as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${programs[@]}" \
        || warn "Nicht alle Programme ließen sich installieren. Unter „Entdecken“ geht es später." \
            "Not all programs could be installed. \"Discover\" has them later."
}

# A login screen that was not there before, and the start that leads to it.
set_up_login() {
    as_root systemctl unmask --runtime sddm.service >/dev/null 2>&1 || true
    as_root install -d -m 755 /etc/sddm.conf.d
    as_root install -m 644 /usr/share/pideck/greeter/sddm.conf /etc/sddm.conf.d/10-pideck-greeter.conf
    [ -e "$root/etc/systemd/system/display-manager.service" ] || as_root systemctl --quiet enable sddm.service || true
    login=sddm
}

start_graphical() {
    local before
    before=$(systemctl get-default 2>/dev/null) || before=
    [ "$before" != graphical.target ] || return 0
    # The service makes this directory, but it may not have run yet.
    as_root install -d -m 755 "${NOTE%/*}"
    # shellcheck disable=SC2016 # for the other shell
    as_root sh -c 'printf "%s\n" "$1" > "$2"' sh "${before:-multi-user.target}" "$NOTE"
    as_root systemctl --quiet set-default graphical.target || true
}

# The Raspberry Pi Imager sets the time zone, but leaves the language English.
offer_german() {
    [ -z "$german" ] && [ -z "$yes" ] || return 0
    case "$(readlink "$root/etc/localtime" 2>/dev/null)" in
        */Europe/Berlin | */Europe/Vienna | */Europe/Zurich) ;;
        *) return 0 ;;
    esac
    offer "" "Switch the system to German? / Das System auf Deutsch umstellen?" || return 0
    german=1 to_german=1
}

become_german() {
    as_root sed -i 's/^# *\(de_DE.UTF-8 UTF-8\)/\1/' /etc/locale.gen
    as_root locale-gen >/dev/null || return 0
    as_root update-locale LANG=de_DE.UTF-8 || true
}

# Everything there is to ask, before the part that takes long.
ask_ahead() {
    [ -z "$yes" ] || return 0
    # Without a terminal nobody can say no, and without all this there would be
    # nothing to see.
    have_terminal || { programs=(); return 0; }
    if ! offer "So einrichten?" "Set it up like this?"; then
        say "   Nichts geändert." "   Nothing changed."
        exit 0
    fi
    if [ ${#programs[@]} -gt 0 ]; then
        offer "Auch die Programme für den Alltag?" "The programs for every day too?" || programs=()
    fi
    # Never without being asked, whoever finds the deck would be in.
    if [ "$(id -u)" -ne 0 ] \
        && confirm "Nach dem Einschalten ohne Passwort starten?" "Start without a password after switching on?"; then
        autologin=1
    fi
    if offer "Am Ende gleich neu starten?" "Restart as soon as it is done?"; then restart=1; fi
}

# Makes the deck start into Pi-Deck. Everything goes through the service, so
# the history of Pi-Deck can take it back.
become_interface() {
    step "Richte den Start ein" "Setting up the start"
    # Sees the directories of the login screen only after a new start.
    as_root systemctl restart pideckd.service || true
    as_root pideckctl system session pideck \
        || warn "Bitte auf dem Anmeldebildschirm die Sitzung „Pi-Deck“ wählen." "Please choose the session \"Pi-Deck\" on the login screen."
    if [ "$login" = sddm ]; then
        as_root pideckctl system tweak login-screen on || true
    fi
    if [ -n "$autologin" ]; then
        as_root pideckctl system autologin on --user "$(id -un)" || true
    fi
    start_graphical
}

install_deck() {
    local lite='' to_german='' autologin='' restart=''
    check_system
    look_around
    if [ ${#desktops[@]} -eq 0 ]; then
        lite=1
        [ -n "$check" ] || offer_german
    fi
    show_plan
    if [ -n "$check" ]; then exit 0; fi
    [ -z "$lite" ] || ask_ahead
    local new_login=''
    if [ -z "$login" ]; then
        new_login=1
        # Whoever starts the desktop by hand may want to keep it that way.
        if [ -z "$lite" ] && ! confirm "SDDM als Anmeldebildschirm installieren?" "Install SDDM as the login screen?"; then
            new_login=''
            extra=("${extra[@]/#sddm/}")
        fi
    fi
    local dir
    dir=$(mktemp -d)
    # shellcheck disable=SC2064
    trap "rm -rf '$dir'" EXIT
    download "$dir"
    verify "$dir"

    # apt reads the file as a user of its own.
    chmod 755 "$dir"
    chmod 644 "$dir/$package"
    step "Installiere, dafür fragt sudo nach deinem Passwort" "Installing, sudo will ask for your password"
    # Something may have been cut off before, then apt refuses to work.
    as_root dpkg --configure -a || true
    as_root apt-get update -qq || warn "Die Paketlisten ließen sich nicht erneuern." "The package lists could not be refreshed."
    add_parts
    as_root apt-get install -y "$dir/$package"
    [ -z "$lite" ] || add_programs
    [ -z "$new_login" ] || set_up_login
    if [ -n "$lite" ]; then
        [ -z "$to_german" ] || become_german
        become_interface
    elif [ -n "$new_login" ]; then
        start_graphical
    fi

    echo
    step "${bold}Pi-Deck $(dpkg-query -W -f '${Version}' pideck) ist installiert.${plain}" \
        "${bold}Pi-Deck $(dpkg-query -W -f '${Version}' pideck) is installed.${plain}"
    if [ -n "$lite" ]; then
        say "   Öffnen:      neu starten, dann ist es da" "   Open:        restart, then it is there"
        say "   Notausgang:  Strg + Alt + F2 führt zur Textkonsole" "   Way out:     Ctrl + Alt + F2 leads to the text console"
    else
        say "   Öffnen:      „Pi-Deck“ im Startmenü oder pideck-shell" "   Open:        \"Pi-Deck\" in the menu or pideck-shell"
        say "   Statt Desktop: in Pi-Deck unter Einstellungen, Gerät" "   Instead of the desktop: in Pi-Deck under Settings, Device"
    fi
    say "   Messwerte:   pideckctl status" "   Readings:    pideckctl status"
    say "   Vorprüfung:  pideckctl doctor" "   Check-up:    pideckctl doctor"
    say "   Updates holt Pi-Deck ab jetzt selbst, unter System." "   From now on Pi-Deck fetches updates itself, under System."

    if [ -n "$lite" ]; then
        if [ -n "$restart" ]; then
            step "Neustart" "Restarting"
            as_root systemctl reboot
        fi
    elif [ "$(id -u)" -ne 0 ] && [ -n "${WAYLAND_DISPLAY:-${DISPLAY:-}}" ] && [ -z "$yes" ] \
        && confirm "Jetzt öffnen?" "Open it now?"; then
        setsid pideck-shell >/dev/null 2>&1 < /dev/null &
    fi
}

uninstall_deck() {
    dpkg-query -W pideck >/dev/null 2>&1 || fail "Pi-Deck ist nicht installiert." "Pi-Deck is not installed."
    confirm "Pi-Deck mit Einstellungen und Verlauf entfernen?" "Remove Pi-Deck with its settings and history?" \
        || { say "   Nichts geändert." "   Nothing changed."; exit 0; }
    local before=''
    before=$(as_root cat "$NOTE" 2>/dev/null) || before=
    as_root apt-get purge -y pideck
    if [ -n "$before" ] && [ -z "$(find_desktops)" ]; then
        # Nothing is left that a login screen could start.
        as_root systemctl set-default "$before" >/dev/null 2>&1 || true
        say "   Das System startet wieder in die Textkonsole. Was nur für Pi-Deck da war, entfernt „sudo apt autoremove“." \
            "   The system starts into the text console again. \"sudo apt autoremove\" removes what was only there for Pi-Deck."
    fi
    local config=${XDG_CONFIG_HOME:-$HOME/.config}
    rm -f "$config/autostart/io.github.screase3d.PiDeck.desktop" "$config/pideck/shell.ini"
    rmdir "$config/pideck" 2>/dev/null || true
    step "Entfernt. Den Lüfter regelt wieder der Kernel." "Removed. The kernel controls the fan again."
}

main() {
    version='' yes='' package='' check='' minimal=''
    local action=install_deck
    while [ $# -gt 0 ]; do
        case "$1" in
            --version) version=${2:-}; version=${version#v}; shift ;;
            --version=*) version=${1#*=}; version=${version#v} ;;
            --uninstall) action=uninstall_deck ;;
            --check) check=1 ;;
            --minimal) minimal=1 ;;
            -y | --yes) yes=1 ;;
            -h | --help) sed -n '2,/^set /{/^#/s/^# \{0,1\}//p}' "$0" 2>/dev/null; exit 0 ;;
            *) fail "Unbekannte Option: $1" "Unknown option: $1" ;;
        esac
        shift
    done
    case "$version" in *[!0-9A-Za-z.-]*) fail "Das ist keine Version: $version" "Not a version: $version" ;; esac
    printf '\n   %sPI%s//%sDECK%s\n\n' "$bold" "$orange" "$plain$bold" "$plain"
    "$action"
}

# At the very end, so that a half downloaded script does nothing.
main "$@"
