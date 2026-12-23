#!/usr/bin/env bash
# Installs Pi-Deck on a Raspberry Pi 5 with Debian 13 or Raspberry Pi OS "Trixie".
#
#   curl -fsSL https://raw.githubusercontent.com/Screase3D/Pi-Deck/main/install.sh | bash
#
# Options (after "bash -s --" when piped):
#   --version 0.3.0   a certain version instead of the newest one
#   --uninstall       remove Pi-Deck, the kernel controls the fan again
#   --yes             ask nothing
#
# The script downloads the package of the newest release, compares its
# checksum and hands it to apt. It needs root only for apt and asks for the
# password itself, so do not start it with sudo.
#
# PIDECK_DOWNLOAD can point to a mirror with the layout of a GitHub release.
# shellcheck disable=SC1111 # German quotation marks
set -euo pipefail

readonly REPO="Screase3D/Pi-Deck"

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

# The answers come from the terminal, because the script itself may arrive
# through standard input. Without a terminal the answer is no.
confirm() {
    [ -n "$yes" ] && return 0
    local answer=
    { read -r -p "   $(say "$1 [j/N] " "$2 [y/N] ")" answer < /dev/tty; } 2>/dev/null || return 1
    case "$answer" in [jJyY]*) return 0 ;; *) return 1 ;; esac
}

as_root() {
    if [ "$(id -u)" -eq 0 ]; then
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
    [ "$arch" = arm64 ] || fail "Pi-Deck gibt es nur für 64-Bit-ARM, hier läuft $arch." "Pi-Deck only exists for 64-bit ARM, this is $arch."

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
        package=$(awk '$2 ~ /^\*?pideck_[0-9][0-9A-Za-z.~-]*_arm64\.deb$/ { sub(/^\*/, "", $2); print $2; exit }' "$1/SHA256SUMS")
        [ -n "$package" ] || fail "Zu dieser Version gibt es kein Paket." "There is no package for this version."
        step "Lade $package" "Downloading $package"
        fetch "$base/$package" "$1/$package" || fail "Der Download ist abgebrochen." "The download broke off."
    elif [ -z "${PIDECK_DOWNLOAD:-}" ] && command -v gh >/dev/null && gh auth status >/dev/null 2>&1; then
        # A private repository is only visible to somebody who is signed in.
        step "Lade über deine GitHub-Anmeldung" "Downloading with your GitHub login"
        gh release download ${version:+"v$version"} --repo "$REPO" --dir "$1" --pattern 'pideck_*_arm64.deb' --pattern SHA256SUMS \
            || fail "Es gibt noch kein Release." "There is no release yet."
        package=$(cd "$1" && ls pideck_*_arm64.deb)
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

install_deck() {
    check_system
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
    as_root apt-get update -qq || warn "Die Paketlisten ließen sich nicht erneuern." "The package lists could not be refreshed."
    as_root apt-get install -y "$dir/$package"

    echo
    step "${bold}Pi-Deck $(dpkg-query -W -f '${Version}' pideck) ist installiert.${plain}" \
        "${bold}Pi-Deck $(dpkg-query -W -f '${Version}' pideck) is installed.${plain}"
    say "   Öffnen:      „Pi-Deck“ im Startmenü oder pideck-shell" "   Open:        \"Pi-Deck\" in the menu or pideck-shell"
    say "   Messwerte:   pideckctl status" "   Readings:    pideckctl status"
    say "   Vorprüfung:  pideckctl doctor" "   Check-up:    pideckctl doctor"
    say "   Updates holt Pi-Deck ab jetzt selbst, unter System." "   From now on Pi-Deck fetches updates itself, under System."

    if [ "$(id -u)" -ne 0 ] && [ -n "${WAYLAND_DISPLAY:-${DISPLAY:-}}" ] && [ -z "$yes" ] \
        && confirm "Jetzt öffnen?" "Open it now?"; then
        setsid pideck-shell >/dev/null 2>&1 < /dev/null &
    fi
}

uninstall_deck() {
    dpkg-query -W pideck >/dev/null 2>&1 || fail "Pi-Deck ist nicht installiert." "Pi-Deck is not installed."
    confirm "Pi-Deck mit Einstellungen und Verlauf entfernen?" "Remove Pi-Deck with its settings and history?" \
        || { say "   Nichts geändert." "   Nothing changed."; exit 0; }
    as_root apt-get purge -y pideck
    local config=${XDG_CONFIG_HOME:-$HOME/.config}
    rm -f "$config/autostart/io.github.screase3d.PiDeck.desktop" "$config/pideck/shell.ini"
    rmdir "$config/pideck" 2>/dev/null || true
    step "Entfernt. Den Lüfter regelt wieder der Kernel." "Removed. The kernel controls the fan again."
}

main() {
    version='' yes='' package=''
    local action=install_deck
    while [ $# -gt 0 ]; do
        case "$1" in
            --version) version=${2:-}; version=${version#v}; shift ;;
            --version=*) version=${1#*=}; version=${version#v} ;;
            --uninstall) action=uninstall_deck ;;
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
