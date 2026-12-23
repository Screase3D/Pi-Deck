#!/usr/bin/python3
"""Lets the interface use Bluetooth devices that do not exist.

    dbus-run-session -- tests/bluetooth.py build/ui/tests/bluetooth-test

Needs python3-dbusmock.
"""

import os
import subprocess
import sys
import time

import dbus
import dbus.mainloop.glib
import dbusmock
from gi.repository import GLib

BLUEZ = "org.bluez"


def main():
    # The interface looks on the system bus, here both are the same.
    os.environ["DBUS_SYSTEM_BUS_ADDRESS"] = os.environ["DBUS_SESSION_BUS_ADDRESS"]
    server = subprocess.Popen(
        [sys.executable, "-m", "dbusmock", "--system", "--template", "bluez5"], stdout=subprocess.DEVNULL)
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
    try:
        bus = dbus.SystemBus()
        loop = GLib.MainLoop()
        connected = {}

        def remember(interface, changed, _gone, path=None):
            """The stand-in tells about a connection, but forgets it itself."""
            state = changed.get("Connected")
            if state is not None and connected.get(path) != bool(state):
                connected[path] = bool(state)
                device = dbus.Interface(bus.get_object(BLUEZ, path), dbusmock.MOCK_IFACE)
                device.UpdateProperties(interface, {"Connected": state})

        bus.add_signal_receiver(remember, "PropertiesChanged", dbus.PROPERTIES_IFACE, path_keyword="path")
        for _ in range(100):
            if bus.name_has_owner(BLUEZ):
                break
            time.sleep(0.05)
        mock = dbus.Interface(bus.get_object(BLUEZ, "/org/bluez"), BLUEZ + ".Mock")
        mock.AddAdapter("hci0", "deck")
        for address, name in (("11:22:33:44:55:66", "Pad"), ("AA:BB:CC:DD:EE:FF", "Buds")):
            path = mock.AddDevice("hci0", address, name)
            device = dbus.Interface(bus.get_object(BLUEZ, path), dbusmock.MOCK_IFACE)
            if name == "Pad":
                device.UpdateProperties(BLUEZ + ".Device1", {"Paired": True})
        test = subprocess.Popen(sys.argv[1:])
        GLib.timeout_add(100, lambda: test.poll() is None or loop.quit())
        GLib.timeout_add_seconds(120, test.kill)
        loop.run()
        return test.returncode
    finally:
        server.terminate()


if __name__ == "__main__":
    sys.exit(main())
