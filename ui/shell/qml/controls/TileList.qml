import QtQuick
import PiDeck

// The switches the quick menu can have, and what they say.
QtObject {
    id: tiles

    readonly property var standard: ["wifi", "bluetooth", "mute", "cooling", "values", "night", "keyboard", "picture", "quiet"]
    // Nine fit next to everything else.
    readonly property int most: 9
    readonly property var chosen: Prefs.tiles.length > 0 ? Prefs.tiles.filter(id => names[id]) : standard
    readonly property var names: ({
        wifi: { icon: "wifi", label: qsTr("Wi-Fi") },
        bluetooth: { icon: "bluetooth", label: qsTr("Bluetooth") },
        mute: { icon: "sound", label: qsTr("Mute") },
        cooling: { icon: "snow", label: qsTr("Extra cooling") },
        values: { icon: "gauge", label: qsTr("Readings") },
        bar: { icon: "minus", label: qsTr("Bar") },
        night: { icon: "moon", label: qsTr("Night light") },
        keyboard: { icon: "keyboard", label: qsTr("Keyboard") },
        picture: { icon: "camera", label: qsTr("Picture") },
        quiet: { icon: "bell", label: qsTr("Quiet") },
        look: { icon: "sun", label: qsTr("Bright") },
        tunnel: { icon: "link", label: qsTr("Tunnel") },
        today: { icon: "calendar", label: qsTr("Day") },
        later: { icon: "timer", label: qsTr("Off later") },
        lock: { icon: "lock", label: qsTr("Lock") },
        screen: { icon: "screen-off", label: qsTr("Screen off") },
        files: { icon: "folder", label: qsTr("Files") },
        terminal: { icon: "terminal", label: qsTr("Terminal") },
        send: { icon: "phone", label: qsTr("Phone") },
        remote: { icon: "link", label: qsTr("Remote") }
    })
    readonly property var fan: Daemon.settings.config?.fan ?? {}
    readonly property var cool: (Daemon.settings.presets ?? {}).cool

    // Some only make sense without a desktop below.
    function there(id: string): bool {
        switch (id) {
        case "values": case "bar": case "night": case "keyboard": case "picture": case "quiet": case "screen": case "remote": return Desk.alone;
        case "lock": return Desk.alone && Session.canLock();
        }
        return true;
    }
    function usable(id: string): bool {
        switch (id) {
        case "wifi": return Network.wifiPresent;
        case "bluetooth": return Bluetooth.present;
        case "mute": return Audio.available;
        case "cooling": return Daemon.connected && (Daemon.machine.has_fan ?? false);
        case "night": return Tint.curves || Tint.matrix;
        case "tunnel": return Tunnels.list.length > 0;
        }
        return true;
    }
    function on(id: string): bool {
        switch (id) {
        case "wifi": return Network.wifiOn;
        case "bluetooth": return Bluetooth.on;
        case "mute": return Audio.muted;
        case "cooling": return fan.mode === "custom" && Fmt.sameCurve(fan.curve, cool);
        case "values": return Prefs.overlay;
        case "bar": return Prefs.bar;
        case "night": return Prefs.nightLight !== "off";
        case "keyboard": return Desk.keyboard;
        case "picture": return Recorder.running;
        case "quiet": return Prefs.quiet;
        case "look": return Theme.bright;
        case "tunnel": return Tunnels.on;
        case "later": return Timers.offAt > 0;
        case "remote": return Prefs.remote;
        }
        return false;
    }
    function icon(id: string): string {
        switch (id) {
        case "mute": return Audio.muted ? "sound-off" : "sound";
        case "picture": return Recorder.running ? "stop" : "camera";
        case "quiet": return Prefs.quiet ? "bell-off" : "bell";
        }
        return names[id]?.icon ?? "grid";
    }
    // What to show instead of the name.
    function news(id: string): string {
        switch (id) {
        case "wifi": return Network.kind === "wifi" ? Network.name : "";
        case "bluetooth": return Bluetooth.devices.find(d => d.connected)?.name ?? "";
        case "picture": return Recorder.running ? qsTr("Stop %1").arg(Math.floor(Recorder.seconds / 60) + ":" + String(Recorder.seconds % 60).padStart(2, "0")) : "";
        case "remote": return Remote.visitors[0]?.name ?? "";
        case "later": return Timers.offAt > 0 ? qsTr("Off at %1").arg(Qt.formatTime(new Date(Timers.offAt), "hh:mm")) : "";
        }
        return "";
    }
}
