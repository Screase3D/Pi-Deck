#!/bin/bash
# Builds the Debian package into dist/.
#
#   packaging/build-deb.sh           for this machine
#   packaging/build-deb.sh arm64     cross build, needs gcc-aarch64-linux-gnu
#
# CARGO can name another cargo, SKIP_BUILD=1 packs what is already compiled.
set -euo pipefail
cd "$(dirname "$0")/.."

host=$(dpkg --print-architecture)
arch=${1:-$host}
cargo=${CARGO:-cargo}
case $arch in
    arm64) triple=aarch64-unknown-linux-gnu ;;
    amd64) triple=x86_64-unknown-linux-gnu ;;
    *) echo "unknown architecture: $arch" >&2; exit 1 ;;
esac

version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
target_dir=${CARGO_TARGET_DIR:-target}
bin=$target_dir/$triple/release

if [ -z "${SKIP_BUILD:-}" ]; then
    "$cargo" build --release --locked --target "$triple" -p pideckd -p pideckctl
fi

root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
chmod 755 "$root"

install -Dm755 -t "$root/usr/bin" "$bin/pideckd" "$bin/pideckctl"
install -Dm644 -t "$root/usr/lib/systemd/system" packaging/files/pideckd.service
install -Dm644 -t "$root/usr/share/dbus-1/system-services" \
    packaging/files/io.github.screase3d.PiDeck1.service
install -Dm644 -t "$root/usr/share/dbus-1/system.d" \
    packaging/files/io.github.screase3d.PiDeck1.conf
install -Dm644 -t "$root/usr/share/polkit-1/actions" \
    packaging/files/io.github.screase3d.pideck.policy
install -Dm644 README.md "$root/usr/share/doc/pideck/README.md"

depends="libc6 (>= 2.39), libgcc-s1, dbus, polkitd, systemd"

install -d "$root/DEBIAN"
install -m755 -t "$root/DEBIAN" packaging/debian/{postinst,prerm,postrm}
sed -e "s/@VERSION@/${version//-/\~}/" \
    -e "s/@ARCH@/$arch/" \
    -e "s/@SIZE@/$(du -sk --exclude=DEBIAN "$root" | cut -f1)/" \
    -e "s/@DEPENDS@/$depends/" \
    packaging/debian/control.in > "$root/DEBIAN/control"

mkdir -p dist
package=dist/pideck_${version}_${arch}.deb
dpkg-deb --build --root-owner-group -Zxz "$root" "$package" >/dev/null
echo "$package"
