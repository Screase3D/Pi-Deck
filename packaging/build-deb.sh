#!/bin/bash
# Builds the Debian package into dist/.
#
#   packaging/build-deb.sh           for this machine
#   packaging/build-deb.sh arm64     cross build, needs g++-aarch64-linux-gnu
#                                    and the arm64 packages of Qt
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
ui=$target_dir/ui-$arch

if [ -z "${SKIP_BUILD:-}" ]; then
    "$cargo" build --release --locked --target "$triple" -p pideckd -p pideckctl -p pideck-session
    options=(-DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr -DBUILD_TESTING=OFF)
    if [ "$arch" != "$host" ]; then
        # Usually another Qt version than on the target, so no compiled QML.
        options+=(-DCMAKE_TOOLCHAIN_FILE="$PWD/ui/cmake/aarch64.cmake" -DPIDECK_QML_CACHE=OFF)
    fi
    cmake -S ui -B "$ui" "${options[@]}" >/dev/null
    # Without a number make starts everything at once and runs out of memory.
    cmake --build "$ui" --parallel "$(nproc)"
fi

root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
chmod 755 "$root"

install -Dm755 -t "$root/usr/bin" "$bin/pideckd" "$bin/pideckctl" "$bin/pideck-session"
install -Dm644 -t "$root/usr/share/pideck/session" packaging/session/rc.xml packaging/session/themerc-override
packaging/pages.sh "$root/usr/share/pideck/remote"
install -Dm644 third-party/novnc/LICENSE.txt "$root/usr/share/doc/pideck/noVNC-LICENSE.txt"
install -Dm644 third-party/novnc/AUTHORS "$root/usr/share/doc/pideck/noVNC-AUTHORS"
install -Dm644 -t "$root/usr/share/pideck/greeter" packaging/greeter/rc.xml packaging/greeter/sddm.conf
install -Dm644 -t "$root/usr/share/wayland-sessions" packaging/session/pideck.desktop
install -Dm644 -t "$root/usr/share/plymouth/themes/pideck" packaging/splash/*.png packaging/splash/pideck.plymouth packaging/splash/pideck.script
install -Dm644 -t "$root/usr/share/xdg-desktop-portal" packaging/session/pideck-portals.conf
install -Dm644 -t "$root/usr/lib/systemd/system" packaging/files/pideckd.service
install -Dm644 -t "$root/usr/lib/udev/rules.d" packaging/files/70-pideck.rules
install -Dm644 -t "$root/usr/lib/NetworkManager/conf.d" packaging/files/90-pideck-address.conf
install -Dm644 -t "$root/usr/lib/modules-load.d" packaging/files/pideck.conf
install -Dm644 -t "$root/usr/share/dbus-1/system-services" \
    packaging/files/io.github.screase3d.PiDeck1.service
install -Dm644 -t "$root/usr/share/dbus-1/system.d" \
    packaging/files/io.github.screase3d.PiDeck1.conf
install -Dm644 -t "$root/usr/share/polkit-1/actions" \
    packaging/files/io.github.screase3d.pideck.policy
DESTDIR=$root cmake --install "$ui" --strip >/dev/null
install -Dm644 -t "$root/usr/share/applications" \
    packaging/files/io.github.screase3d.PiDeck.desktop \
    packaging/files/io.github.screase3d.PiDeck.Camera.desktop
install -Dm644 assets/logo/symbol.svg \
    "$root/usr/share/icons/hicolor/scalable/apps/io.github.screase3d.PiDeck.svg"
install -Dm644 assets/logo/camera.svg \
    "$root/usr/share/icons/hicolor/scalable/apps/io.github.screase3d.PiDeck.Camera.svg"
install -Dm644 ui/shell/fonts/Inter-LICENSE.txt "$root/usr/share/doc/pideck/Inter-LICENSE.txt"
install -Dm644 ui/shell/fonts/JetBrainsMono-LICENSE.txt "$root/usr/share/doc/pideck/JetBrainsMono-LICENSE.txt"
install -Dm644 ui/shell/signs/LICENSE "$root/usr/share/doc/pideck/emojibase-LICENSE.txt"
install -Dm644 LICENSE "$root/usr/share/doc/pideck/copyright"
install -Dm644 README.md "$root/usr/share/doc/pideck/README.md"

depends="libc6 (>= 2.39), libgcc-s1, libstdc++6, zlib1g, dbus, polkitd, systemd"
# The names in Debian 13, then those in Ubuntu 24.04. There the plugin for SVG
# is part of the library, in Debian the library alone draws no icons.
depends+=", libqt6core6t64 (>= 6.4), libqt6dbus6 | libqt6dbus6t64, libqt6gui6 | libqt6gui6t64"
depends+=", libqt6qml6, libqt6quick6, qml6-module-qtquick, qml6-module-qtquick-window"
depends+=", qml6-module-qtqml-workerscript"
# The descriptions of the programs in Debian.
depends+=", libappstreamqt3"
depends+=", qt6-svg-plugins | libqt6svg6 (<< 6.5), qt6-wayland"
# The ground of the session without a desktop.
depends+=", labwc, xwayland, dbus-user-session, grim"
# Tells other programs whether to be dark or bright.
depends+=", libglib2.0-bin"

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
