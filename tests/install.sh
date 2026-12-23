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
    cat > "$work/bin/dpkg-query" <<STUB
#!/bin/sh
echo "$version"
STUB
    printf '#!/bin/sh\nexec "$@"\n' > "$work/bin/sudo"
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
    check "is installed" bash install.sh --version "v$version" --yes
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

calls=$(wc -l < "$work/calls")
printf 'x' >> "$site/latest/download/$file"
check "checksum does not match" bash install.sh
echo "0000  other.deb" > "$site/latest/download/SHA256SUMS"
check "no package for this version" bash install.sh
[ "$(wc -l < "$work/calls")" = "$calls" ] || { echo "apt ran although the check failed" >&2; exit 1; }
echo "all good"
