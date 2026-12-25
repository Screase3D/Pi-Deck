import QtQuick
import PiDeck

// What still keeps the system from fitting a handheld, and the way to change
// all of it at once.
QtObject {
    id: root

    readonly property var tweaks: (Daemon.tweaks.tweaks ?? []).filter(t => (t.possible || t.on) && !["boot-logo", "login-screen"].includes(t.id))
    // Two programs can wait for the network, for the user it is one thing. All
    // other services have a page of their own.
    readonly property var waits: (Daemon.tweaks.services ?? []).filter(s => s.unit.includes("wait-online"))
    readonly property var services: waits.length === 0 ? [] : [{ unit: waits[0].unit, enabled: waits.some(s => s.enabled), seconds: Math.max(...waits.map(s => s.enabled ? s.seconds : 0)) }]
    // Everything that is not yet how it should be. A hole in the firewall is for
    // those who need it.
    readonly property var open: tweaks.filter(t => !t.on && t.id !== "phone-door").map(t => ({ key: "tweak", value: { id: t.id, on: true } }))
        .concat(waits.filter(s => s.enabled).map(s => ({ key: "service", value: { unit: s.unit, enabled: false } })))
    readonly property int count: open.filter(o => o.key === "tweak").length + services.filter(s => s.enabled).length

    // One after the other, the service only does one thing at a time.
    property var waiting: []
    readonly property bool working: waiting.length > 0
    function begin(): void {
        waiting = open;
        next();
    }
    function wait(on: bool): void {
        const change = on ? waits.slice(0, 1) : waits.filter(s => s.enabled);
        waiting = change.map(s => ({ key: "service", value: { unit: s.unit, enabled: on } }));
        next();
    }
    function next(): void {
        if (waiting.length === 0)
            return;
        const one = waiting[0];
        waiting = waiting.slice(1);
        Daemon.change(one.key, one.value);
    }
    readonly property Connections answers: Connections {
        target: Daemon
        function onDone(action: string): void { if (action === "change") root.next(); }
        // Somebody who does not enter the password does not want to be asked again.
        function onFailed(): void { root.waiting = []; }
    }
}
