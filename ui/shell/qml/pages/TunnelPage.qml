import QtQuick
import PiDeck

// The way home from other networks.
Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal confirmRequested(string title, string text, string action, var callback)
    signal menuRequested(string title, string text, var entries, var callback, var refused)
    signal noticeRequested(string text)
    signal openRequested(string id)
    readonly property var hints: [
        { key: "Enter", label: Tunnels.list.length > 0 ? qsTr("Switch") : qsTr("Add") },
        { key: "Esc", label: qsTr("Back") }
    ]
    // Where the keys begin.
    readonly property Item entry: some ? null : add
    readonly property bool some: Tunnels.list.length > 0
    readonly property string purpose: qsTr("Through a tunnel with WireGuard the deck reaches your NAS and the PC you stream from, wherever you are. What you do in a hotel Wi-Fi stays private as well, if the tunnel carries everything.")
    readonly property bool athome: Prefs.tunnelHomes.includes(Tunnels.place) || Tunnels.list.some(t => t.inside)
    readonly property var chosen: Tunnels.list.find(t => t.id === Prefs.tunnelAway)

    onShownChanged: {
        if (shown) {
            Tunnels.refresh();
            page.look();
        }
    }
    function look(): void {
        Tunnels.look([Places.home, Places.home + "/Downloads", Places.home + "/Documents", Places.home + "/Dokumente"].concat(Drives.list.filter(d => d.path).map(d => d.path)));
    }
    function choose(): void {
        const entries = Tunnels.files.map(f => ({ id: f.path, icon: "file", label: f.name, detail: f.path.replace(Places.home, "~") }));
        entries.push({ id: ":clipboard", icon: "paste", label: qsTr("From the clipboard"), detail: qsTr("The whole text of the file") });
        entries.push({ id: ":phone", icon: "phone", label: qsTr("Send it from the phone"), detail: qsTr("Then come back here") });
        menuRequested(qsTr("Which tunnel?"), qsTr("Your router or server gives you a file for WireGuard, it ends with .conf."), entries, id => {
            if (id === ":phone")
                openRequested("transfer");
            else if (id === ":clipboard")
                Tunnels.isTunnel(Session.clipboard()) ? Tunnels.addText(Session.clipboard(), qsTr("Tunnel %1").arg(Tunnels.list.length + 1)) : noticeRequested(qsTr("There is no tunnel in the clipboard."));
            else
                Tunnels.addFile(id);
        }, null);
    }
    function switchAway(): void {
        if (chosen) {
            Prefs.tunnelAway = "";
            return;
        }
        const use = id => {
            if (Prefs.tunnelHomes.length === 0 && Tunnels.place !== "" && !Tunnels.on)
                Prefs.tunnelHomes = [Tunnels.place];
            Prefs.tunnelAway = id;
        };
        if (Tunnels.list.length === 1)
            use(Tunnels.list[0].id);
        else
            menuRequested(qsTr("Which tunnel?"), "", Tunnels.list.map(t => ({ id: t.id, icon: "lock", label: t.name })), use, null);
    }
    Connections {
        target: Tunnels
        function onAdded(name: string, path: string, commands: bool): void {
            if (!page.shown)
                return;
            const note = commands ? " " + qsTr("Commands in it are left out.") : "";
            if (path === "")
                page.noticeRequested(qsTr("%1 is there.").arg(name) + note);
            else
                page.confirmRequested(qsTr("%1 is there").arg(name), qsTr("The file holds the secret key and is not needed any more.") + note, qsTr("Delete the file"), () => {
                    Tunnels.dropFile(path);
                    page.look();
                });
        }
    }

    Panel {
        id: main
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68 }
        height: 422
        Column {
            anchors { fill: parent; margins: 14 }
            spacing: 8
            visible: page.some
            Repeater {
                model: Math.min(Tunnels.list.length, 5)
                Item {
                    id: entry
                    required property int index
                    readonly property var tunnel: Tunnels.list[index] ?? ({})
                    width: parent.width
                    height: 62
                    SwitchRow {
                        anchors { left: parent.left; right: end.left; rightMargin: 8 }
                        label: entry.tunnel.name ?? ""
                        detail: entry.tunnel.busy ? qsTr("Being set up …") : entry.tunnel.on ? qsTr("On") + (page.athome ? ", " + qsTr("although you are at home") : "") : entry.tunnel.id === Prefs.tunnelAway ? qsTr("Comes on by itself elsewhere") : qsTr("Off")
                        on: entry.tunnel.on ?? false
                        onToggled: Tunnels.set(entry.tunnel.id, !on)
                    }
                    DeckButton {
                        id: end
                        anchors.right: parent.right
                        width: 56; height: 62
                        padding: 0
                        icon: "trash"
                        Accessible.name: qsTr("Remove %1").arg(entry.tunnel.name ?? "")
                        onClicked: page.confirmRequested(qsTr("Remove %1?").arg(entry.tunnel.name), qsTr("The deck forgets the key. To come back you need the file again."), qsTr("Remove"), () => Tunnels.remove(entry.tunnel.id))
                    }
                }
            }
        }
        DeckText {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 20 }
            visible: page.some && Tunnels.list.length < 4
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            lineHeight: 1.25
            font.pixelSize: 15
            color: Theme.quiet
            text: page.purpose
        }
        Column {
            anchors.centerIn: parent
            width: parent.width - 80
            spacing: 14
            visible: !page.some
            Glyph { anchors.horizontalCenter: parent.horizontalCenter; name: "lock"; tone: Theme.accent; size: 46 }
            Heading { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: qsTr("On the road as at home"); font.pixelSize: 23 }
            DeckText {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                lineHeight: 1.25
                color: Theme.quiet
                text: page.purpose
            }
        }
    }
    Panel {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: main.top }
        width: 340
        height: 422
        Column {
            x: 16; y: 14
            width: parent.width - 32
            spacing: 10
            Heading { text: qsTr("On the road"); height: 32 }
            SwitchRow {
                width: parent.width
                enabled: page.some
                label: qsTr("By itself")
                detail: page.chosen ? qsTr("%1, off at home").arg(page.chosen.name) : qsTr("On elsewhere, off at home")
                on: !!page.chosen
                onToggled: page.switchAway()
            }
            SwitchRow {
                width: parent.width
                enabled: Tunnels.place !== ""
                label: qsTr("This is home")
                detail: Tunnels.place === "" ? qsTr("Not connected") : Tunnels.placeName
                on: page.athome
                onToggled: Prefs.tunnelHomes = on ? Prefs.tunnelHomes.filter(p => p !== Tunnels.place) : Prefs.tunnelHomes.concat([Tunnels.place])
            }
            DeckText {
                width: parent.width
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                lineHeight: 1.2
                font.pixelSize: 14
                color: Theme.quiet
                text: qsTr("What you switch by hand counts until the deck changes the network. If a Wi-Fi first shows a page to log in, the tunnel waits for it.")
            }
        }
        DeckButton {
            id: add
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
            height: 54
            primary: !page.some
            icon: "plus"
            text: qsTr("Add a tunnel")
            onClicked: page.choose()
        }
    }
}
