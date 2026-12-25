import QtQuick
import PiDeck

// Language, clock, keyboard and radio of the system. A country chooses all of
// them at once.
Column {
    id: rows

    readonly property var host: Daemon.host
    signal pickRequested(string title, var entries, string current, var callback)

    spacing: 8
    Component.onCompleted: {
        Layouts.load();
        Daemon.loadHost();
    }

    // The daemon does one thing at a time.
    property var waiting: []
    readonly property bool working: waiting.length > 0
    function next(): void {
        if (waiting.length > 0)
            Daemon.change(waiting[0].key, waiting[0].value);
    }
    function change(changes: var): void {
        const fresh = changes.filter(c => c.value !== undefined && c.value !== "" && c.value !== now(c.key));
        const idle = waiting.length === 0;
        waiting = waiting.concat(fresh);
        if (idle)
            next();
    }
    Connections {
        target: Daemon
        enabled: rows.working
        function onDone(action: string): void {
            if (action !== "change")
                return;
            rows.waiting = rows.waiting.slice(1);
            rows.next();
        }
        // Somebody who does not enter the password does not want to be asked again.
        function onFailed(): void { rows.waiting = []; }
    }
    function now(key: string): string {
        return ({ timezone: host.timezone, language: host.language, keyboard: host.keyboard, "wifi-country": host.wifi_country }[key]) ?? "";
    }
    function settle(code: string): void {
        const region = Regions.of(code);
        if (!region.country)
            return;
        change([{ key: "timezone", value: region.timezone }, { key: "language", value: region.language }, { key: "keyboard", value: region.keyboard }]
            .concat(typeof host.wifi_country === "string" ? [{ key: "wifi-country", value: code }] : []));
        type(region.keyboard);
    }
    function fits(code: string): bool {
        const region = Regions.of(code);
        return region.timezone === host.timezone && region.language === host.language && region.keyboard === host.keyboard
            && (typeof host.wifi_country !== "string" || host.wifi_country === code);
    }
    // The session has read the layout when it began.
    function type(keyboard: string): void {
        if (!Desk.alone)
            return;
        const parts = keyboard.split("/");
        Prefs.keyVariant = parts[1] ?? "";
        Prefs.keyLayout = parts[0];
    }
    function chooseCountry(): void {
        const all = Regions.all;
        pickRequested(qsTr("Which country?"), all.map(r => r.name), Regions.countryName(host.wifi_country || "DE"), name => settle(all.find(r => r.name === name).code));
    }

    readonly property string layoutName: {
        const parts = (host.keyboard ?? "").split("/");
        const layout = Layouts.all.find(l => l.id === parts[0]);
        const variant = parts[1] ? layout?.variants.find(v => v.id === parts[1]) : null;
        return variant?.name ?? layout?.name ?? host.keyboard ?? "";
    }

    ActionRow {
        width: parent.width
        enabled: Daemon.connected && !rows.working
        label: qsTr("Time zone")
        value: Fmt.zone(rows.host.timezone)
        onRequested: {
            lists.wanted = "timezone";
            Daemon.askTimezones();
        }
    }
    ActionRow {
        width: parent.width
        enabled: Daemon.connected && !rows.working
        label: qsTr("Language of the system")
        detail: qsTr("For all programs, from the next login on")
        value: Regions.languageName(rows.host.language ?? "")
        onRequested: {
            lists.wanted = "language";
            Daemon.askLanguages();
        }
    }
    ActionRow {
        width: parent.width
        enabled: Daemon.connected && !rows.working && Layouts.all.length > 0
        label: qsTr("Keyboard of the system")
        detail: qsTr("Also for the login screen")
        value: rows.layoutName
        onRequested: {
            const entries = [];
            Layouts.all.forEach(l => {
                entries.push({ id: l.id, name: l.name });
                l.variants.forEach(v => entries.push({ id: l.id + "/" + v.id, name: v.name }));
            });
            rows.pickRequested(qsTr("Which keyboard?"), entries.map(e => e.name), rows.layoutName, name => {
                const id = entries.find(e => e.name === name).id;
                rows.change([{ key: "keyboard", value: id }]);
                rows.type(id);
            });
        }
    }
    ActionRow {
        objectName: "wifiCountry"
        width: parent.width
        visible: typeof rows.host.wifi_country === "string"
        enabled: Daemon.connected && !rows.working
        label: qsTr("Country for the Wi-Fi")
        detail: rows.host.wifi_country ? qsTr("Decides which channels are allowed") : qsTr("Without it, the Wi-Fi may stay off")
        value: rows.host.wifi_country ? Regions.countryName(rows.host.wifi_country) : qsTr("Not chosen")
        onRequested: {
            const all = Regions.all;
            rows.pickRequested(qsTr("Which country?"), all.map(r => r.name), value, name => rows.change([{ key: "wifi-country", value: all.find(r => r.name === name).code }]));
        }
    }
    Connections {
        id: lists
        property string wanted
        target: Daemon
        enabled: wanted !== ""
        function onTimezonesFound(all: var): void {
            if (wanted === "timezone")
                rows.pickRequested(qsTr("Time zone"), all, rows.host.timezone, zone => rows.change([{ key: "timezone", value: zone }]));
            wanted = "";
        }
        function onLanguagesFound(all: var): void {
            if (wanted === "language") {
                const names = all.map(l => Regions.languageName(l));
                rows.pickRequested(qsTr("Language of the system"), names, Regions.languageName(rows.host.language), name => rows.change([{ key: "language", value: all[names.indexOf(name)] }]));
            }
            wanted = "";
        }
    }
}
