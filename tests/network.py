#!/usr/bin/python3
"""Lets the interface join Wi-Fi networks that do not exist.

    dbus-run-session -- tests/network.py build/ui/tests/network-test

Needs python3-dbusmock.
"""

import os
import subprocess
import sys

import dbus
import dbusmock

NM = "org.freedesktop.NetworkManager"
ROOT = "/org/freedesktop/NetworkManager"
PSK, ENTERPRISE = 0x100, 0x200


def main():
    # The interface looks on the system bus, here both are the same.
    os.environ["DBUS_SYSTEM_BUS_ADDRESS"] = os.environ["DBUS_SESSION_BUS_ADDRESS"]
    server = subprocess.Popen(
        [sys.executable, "-m", "dbusmock", "--system", "--template", "networkmanager"], stdout=subprocess.DEVNULL)
    try:
        bus = dbus.SystemBus()
        for _ in range(100):
            if bus.name_has_owner(NM):
                break
            dbusmock.testcase.time.sleep(0.05)
        mock = dbus.Interface(bus.get_object(NM, ROOT), dbusmock.MOCK_IFACE)
        device = mock.AddWiFiDevice("wifi", "wlan0", dbus.UInt32(100))
        points = [
            mock.AddAccessPoint(device, "0", "Home", "00:00:00:00:00:01", dbus.UInt32(2), dbus.UInt32(5180),
                                dbus.UInt32(54000), dbus.Byte(60), dbus.UInt32(PSK)),
            mock.AddAccessPoint(device, "1", "Cafe", "00:00:00:00:00:02", dbus.UInt32(2), dbus.UInt32(2412),
                                dbus.UInt32(54000), dbus.Byte(80), dbus.UInt32(0)),
            mock.AddAccessPoint(device, "2", "Büro", "00:00:00:00:00:03", dbus.UInt32(2), dbus.UInt32(2412),
                                dbus.UInt32(54000), dbus.Byte(40), dbus.UInt32(ENTERPRISE)),
            # The same network once more, further away.
            mock.AddAccessPoint(device, "3", "Home", "00:00:00:00:00:04", dbus.UInt32(2), dbus.UInt32(2412),
                                dbus.UInt32(54000), dbus.Byte(20), dbus.UInt32(PSK)),
        ]
        addresses = dbus.Array([dbus.Array([dbus.UInt32(n) for n in (1, 24, 0)], signature="u")], signature="au")
        settings = dbus.Interface(bus.get_object(NM, ROOT + "/Settings"), NM + ".Settings")
        # The way Plasma stores it: the password belongs to its wallet.
        known = settings.AddConnection(dbus.Dictionary({
            "connection": dbus.Dictionary({"id": "Home", "type": "802-11-wireless"}, signature="sv"),
            "802-11-wireless": dbus.Dictionary({"ssid": dbus.ByteArray(b"Home")}, signature="sv"),
            "802-11-wireless-security": dbus.Dictionary(
                {"key-mgmt": "wpa-psk", "psk-flags": dbus.UInt32(1)}, signature="sv"),
            "ipv4": dbus.Dictionary({"method": "auto", "addresses": addresses}, signature="sv"),
        }, signature="sa{sv}"))
        active = mock.AddActiveConnection([device], known, points[0], "home", dbus.UInt32(2))
        manager = dbus.Interface(bus.get_object(NM, ROOT), dbusmock.MOCK_IFACE)
        manager.AddProperty(NM, "PrimaryConnection", dbus.ObjectPath(active))
        manager.AddProperty(NM, "PrimaryConnectionType", "802-11-wireless")
        wifi = dbus.Interface(bus.get_object(NM, device), dbusmock.MOCK_IFACE)
        wifi.AddProperty(NM + ".Device.Wireless", "ActiveAccessPoint", dbus.ObjectPath(points[0]))

        result = subprocess.run(sys.argv[1:], check=False, timeout=120).returncode
        stored = dbus.Interface(bus.get_object(NM, known), NM + ".Settings.Connection").GetSettings()
        security = stored["802-11-wireless-security"]
        assert security["psk"] == "correct horse" and security["psk-flags"] == 0, security
        assert security["key-mgmt"] == "wpa-psk", security
        # What nobody has asked for stays as it was, whatever its type.
        assert stored["ipv4"]["addresses"] == addresses, stored["ipv4"]
        print("ok: the password is with the system, everything else has stayed")
        return result
    finally:
        server.terminate()
        server.wait()


sys.exit(main())
