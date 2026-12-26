#!/bin/bash
# Does the deck keep the way into its own network when somebody else uses its
# address for a moment? Runs NetworkManager in a network of its own.
#
#   sudo tests/address.sh packaging/files/90-pideck-address.conf
#
# Needs network-manager, iproute2, dnsmasq-base, iputils-arping and dbus-daemon.
set -euo pipefail

if [ -z "${APART:-}" ]; then
    APART=1 exec unshare --net --mount --pid --fork --mount-proc "$0" "$(realpath "$1")"
fi

work=$(mktemp -d)
cp "$1" "$work/ours.conf"
mount -t tmpfs t /run
mkdir -p /run/dbus
for place in /etc/NetworkManager /usr/lib/NetworkManager/conf.d /var/lib/NetworkManager; do
    mount -t tmpfs t "$place"
done
[ ! -d /etc/netplan ] || mount -t tmpfs t /etc/netplan
mkdir -p /etc/NetworkManager/{conf.d,system-connections}
# Read only, so that nobody waits for udev.
mount -t sysfs -o ro s /sys
ip link set lo up
export DBUS_SYSTEM_BUS_ADDRESS=unix:path=/run/dbus/system_bus_socket
dbus-daemon --system --fork --nopidfile 2>/dev/null
sleep 1
unshare --net sleep 600 &
other=$!
sleep 0.5
there() { nsenter --target "$other" --net "$@"; }
ip link add v0 type veth peer name v1
ip link set v1 netns "$other"
there ip link set v1 up
there ip addr add 10.77.0.1/24 dev v1
there dnsmasq --keep-in-foreground --port=0 --interface=v1 --dhcp-range=10.77.0.5,10.77.0.5,255.255.255.0,2h \
    --dhcp-leasefile=/run/leases --no-ping --conf-file=/dev/null --pid-file= >"$work/dhcp.log" 2>&1 &
ip link set v0 up

direct() { ip route | grep -q '^10.77.0.0/24 dev v0'; }
attempt() { # keeps or loses the way
    NetworkManager --debug >"$work/nm.log" 2>&1 &
    local manager=$!
    sleep 3
    nmcli device set v0 managed yes
    nmcli connection add type ethernet ifname v0 con-name test ipv4.method auto ipv6.method disabled >/dev/null 2>&1
    nmcli connection up test >/dev/null
    sleep 1
    direct || { echo "there was no way to begin with"; ip route; tail -n 20 "$work/nm.log"; exit 1; }
    # A sensor wakes up and says twice who it is.
    there ip addr add 10.77.0.5/24 dev v1
    for _ in 1 2 3; do
        there arping -U -c 1 -I v1 10.77.0.5 >/dev/null || true
        sleep 1
    done
    there ip addr del 10.77.0.5/24 dev v1
    sleep 2
    local result=lost
    ! direct || result=kept
    nmcli connection delete test >/dev/null
    kill "$manager"
    wait "$manager" || true
    echo "$result"
}

echo "NetworkManager $(NetworkManager --version), by itself: $(attempt)"
cp "$work/ours.conf" /usr/lib/NetworkManager/conf.d/90-pideck-address.conf
ours=$(attempt)
echo "with the file of Pi-Deck: $ours"
[ "$ours" = kept ]
