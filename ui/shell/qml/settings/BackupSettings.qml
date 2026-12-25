import QtQuick
import PiDeck

Column {
    id: backup

    required property var owner
    readonly property var names: ({ games: qsTr("Saved games and emulators"), projects: qsTr("Projects"), documents: qsTr("Documents"), pictures: qsTr("Pictures"), deck: qsTr("Settings of Pi-Deck") })
    readonly property var details: ({ games: qsTr("Not the games themselves"), projects: qsTr("Without what can be built again"), documents: "", pictures: "" })
    readonly property bool working: Backup.state !== ""

    spacing: 8
    Component.onCompleted: Backup.refresh()

    // Everything that can be written to and is not the deck itself.
    function choosePlace(): void {
        const shares = Daemon.shares.map(s => ({ id: s.path, icon: "server", label: s.name, detail: s.host }));
        const drives = Drives.list.filter(d => d.path).map(d => ({ id: d.path, icon: "usb", label: d.name, detail: Fmt.bytes(d.size) }));
        const entries = shares.concat(drives, [{ id: "", icon: "edit", label: qsTr("Another folder"), detail: qsTr("Enter the path") }]);
        owner.menuRequested(qsTr("Where to?"), shares.length + drives.length ? qsTr("A folder called Pi-Deck is created there.") : qsTr("Plug in a USB drive, or connect a NAS in the files first."), entries, path => {
            if (path !== "")
                Prefs.backupTarget = path + "/Pi-Deck";
            else
                owner.inputRequested({ title: qsTr("Which folder?"), action: qsTr("Use"), value: Prefs.backupTarget, placeholder: "/media/…",
                    check: text => text.startsWith("/") || text.startsWith("~/") ? "" : qsTr("A path begins with a slash.") }, text => Prefs.backupTarget = text.trim().replace(/^~/, Places.home).replace(/\/+$/, ""));
        }, null);
    }
    function offerRestore(one: var): void {
        const all = one.parts;
        const run = parts => owner.confirmRequested(qsTr("Bring it back?"), qsTr("The state of %1 replaces the present one. Nothing is deleted, replaced files go to a folder of their own.").arg(new Date(one.time).toLocaleString(Qt.locale(), Locale.ShortFormat)), qsTr("Bring back"), () => Backup.restore(one.path, parts));
        owner.menuRequested(qsTr("What shall come back?"), new Date(one.time).toLocaleString(Qt.locale(), Locale.ShortFormat),
            [{ id: "", icon: "refresh", label: qsTr("Everything") }].concat(all.map(p => ({ id: p, icon: ({ games: "game", projects: "code", documents: "file", pictures: "image", deck: "settings" })[p] ?? "file", label: backup.names[p] ?? p }))),
            id => run(id === "" ? all : [id]), null);
    }

    ActionRow {
        width: parent.width
        label: qsTr("Place")
        detail: Backup.target === "" ? qsTr("A NAS or a USB drive") : Backup.reachable === "no" ? qsTr("Not connected right now") : Backup.reachable === "same" ? qsTr("On the disk of the deck, lost together with it") : Backup.reachable === "yes" ? qsTr("Connected") : ""
        value: Backup.target === "" ? qsTr("none yet") : Backup.target.replace(/^\/media\/[^/]+\//, "")
        action: Backup.target === "" ? qsTr("Choose") : qsTr("Change")
        enabled: !backup.working
        onRequested: backup.choosePlace()
    }
    Repeater {
        model: ["games", "projects", "documents", "pictures"]
        SwitchRow {
            required property string modelData
            width: backup.width
            label: backup.names[modelData]
            detail: backup.details[modelData]
            on: Prefs.backupParts.includes(modelData)
            onToggled: Prefs.backupParts = on ? Prefs.backupParts.filter(p => p !== modelData) : Prefs.backupParts.concat([modelData])
        }
    }
    SwitchRow {
        width: parent.width
        enabled: Backup.target !== ""
        label: qsTr("Every day by itself")
        detail: qsTr("As soon as the place can be reached and no game runs")
        on: Prefs.backupDaily
        onToggled: Prefs.backupDaily = !Prefs.backupDaily
    }
    Item {
        width: parent.width
        height: 62
        DeckButton {
            objectName: "backupNow"
            anchors.verticalCenter: parent.verticalCenter
            height: 54
            primary: !backup.working
            icon: backup.working ? "stop" : "archive"
            enabled: Backup.target !== "" && Backup.reachable !== "no"
            text: backup.working ? qsTr("Stop") : qsTr("Back up now")
            onClicked: backup.working ? Backup.stop() : Backup.save()
        }
        Column {
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            width: 360
            spacing: 6
            visible: backup.working
            DeckText { text: Backup.state === "check" ? qsTr("Reading it back …") : Backup.state === "restore" ? qsTr("Bringing back …") : qsTr("Saving …"); color: Theme.quiet; font.pixelSize: 15 }
            SlashMeter { width: parent.width; height: 16; bars: 36; value: Backup.progress; limits: [0, 0, 1.1] }
        }
    }
    DeckText {
        width: parent.width
        text: qsTr("The settings of Pi-Deck and the list of your programs are always in it. Not in it: the games themselves, films and music, passwords, Wi-Fi and VPN, logins in browsers. Before you set up the deck anew, copy those by hand.")
        color: Theme.quiet
        font.pixelSize: 14
        wrapMode: Text.Wrap
        elide: Text.ElideNone
        lineHeight: 1.2
    }
    Heading { text: qsTr("Backups"); height: 30; visible: Backup.list.length > 0 }
    Repeater {
        model: Backup.list
        ActionRow {
            required property var modelData
            width: backup.width
            enabled: !backup.working
            label: new Date(modelData.time).toLocaleString(Qt.locale(), Locale.ShortFormat)
            detail: modelData.parts.filter(p => p !== "deck").map(p => backup.names[p] ?? p).join(", ")
            value: Fmt.bytes(modelData.size)
            action: qsTr("Bring back")
            onRequested: backup.offerRestore(modelData)
        }
    }
}
