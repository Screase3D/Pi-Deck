import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal openRequested(string id)
    signal launchRequested(string id)
    signal removalRequested(string program)
    signal menuRequested(string title, string text, var entries, var callback, var refused)
    signal besideRequested(string id)
    function more(program: var): void {
        const pinned = Prefs.pinned.includes(program.id);
        const open = Desk.windows.find(w => w.program === program.id), other = Desk.windows.find(w => w.program !== program.id);
        const entries = [{ id: "pin", icon: "pin", label: pinned ? qsTr("Unpin") : qsTr("Pin to the start page") }];
        if (other)
            entries.unshift({ id: "beside", icon: "split", label: qsTr("Open next to %1").arg(Programs.of(other.program, other.app).name ?? other.app) });
        if (open)
            entries.push({ id: "close", icon: "close", label: qsTr("Close") });
        entries.push({ id: "remove", icon: "trash", label: qsTr("Uninstall …") });
        menuRequested(program.name, program.comment ?? "", entries, id => {
            switch (id) {
            case "pin": Prefs.pin(program.id, !pinned); break;
            case "beside": page.besideRequested(program.id); break;
            case "close": Desk.close(open.id); break;
            default: page.removalRequested(program.id);
            }
        }, null);
    }

    // One of `kinds`, or `recent`, or empty for all.
    property string kind: ""
    readonly property var kinds: [
        { id: "", icon: "grid", label: qsTr("All") },
        { id: "recent", icon: "clock", label: qsTr("Used last") },
        { id: "games", icon: "game", label: qsTr("Games") },
        { id: "web", icon: "globe", label: qsTr("Internet") },
        { id: "media", icon: "image", label: qsTr("Pictures and sound") },
        { id: "office", icon: "note", label: qsTr("Office and learning") },
        { id: "code", icon: "code", label: qsTr("Development") },
        { id: "tools", icon: "tools", label: qsTr("Tools") },
        { id: "system", icon: "settings", label: qsTr("System") }
    ]
    function ofKind(kind: string): var {
        if (kind === "")
            return Programs.list;
        if (kind === "recent")
            return Prefs.recent.map(id => Programs.list.find(p => p.id === id)).filter(p => p);
        return Programs.list.filter(p => p.kind === kind);
    }
    // Every word has to be somewhere.
    readonly property var found: {
        const words = search.text.toLowerCase().split(" ").filter(w => w);
        return ofKind(words.length ? "" : kind).filter(p => {
            const all = (p.name + " " + (p.comment ?? "") + " " + p.id).toLowerCase();
            return words.every(w => all.includes(w));
        });
    }
    function chooseKind(): void {
        menuRequested(qsTr("Which programs?"), "", kinds.map(k => ({ kind: k, count: ofKind(k.id).length })).filter(k => k.count > 0 || k.kind.id === "")
            .map(k => ({ id: k.kind.id, icon: k.kind.icon, label: k.kind.label + " · " + k.count, marked: k.kind.id === page.kind })), id => {
            search.text = "";
            page.kind = id;
        }, null);
    }
    readonly property var hints: [
        { key: "Enter", label: qsTr("Start") },
        { key: "F", label: qsTr("More, or hold with the finger") },
        { key: "Esc", label: qsTr("Back") }
    ]
    // The first program rather than the search above it.
    readonly property Item entry: (grid.count > 0 && grid.contentHeight > 0 ? grid.itemAtIndex(0)?.tile : null) ?? kindButton
    readonly property string note: qsTr("%n program(s)", "", found.length)

    Row {
        anchors { right: parent.right; rightMargin: Theme.margin }
        y: 10
        spacing: 8
        DeckButton {
            id: kindButton
            objectName: "kindButton"
            height: 48
            readonly property var chosen: page.kinds.find(k => k.id === page.kind)
            icon: chosen.icon
            text: chosen.label
            Accessible.description: qsTr("Which programs?")
            onClicked: page.chooseKind()
        }
        TextField {
            id: search
            objectName: "programSearch"
            width: 210
            height: 48
            placeholder: qsTr("Search")
            onAccepted: if (page.found.length > 0) page.launchRequested(page.found[0].id)
        }
    }

    GridView {
        id: grid
        // The margins leave room for the focus ring, which is clipped too.
        anchors { fill: parent; topMargin: 60; leftMargin: Theme.margin - 8; rightMargin: Theme.margin - 12 }
        topMargin: 8
        leftMargin: 8
        bottomMargin: 12
        clip: true
        readonly property int columns: Math.max(4, Math.floor((width - 8) / 165))
        cellWidth: Math.floor((width - 8) / columns)
        cellHeight: 148
        keyNavigationEnabled: false
        cacheBuffer: 4000
        model: page.found
        delegate: Item {
            required property var modelData
            width: grid.cellWidth
            height: grid.cellHeight
            property alias tile: tile
            AppTile {
                id: tile
                anchors { fill: parent; rightMargin: 12; bottomMargin: 12 }
                program: parent.modelData
                running: Desk.windows.some(w => w.program === program.id)
                pinned: Prefs.pinned.includes(program.id)
                onActivated: page.launchRequested(program.id)
                onHeld: page.more(program)
            }
        }
    }
    DeckText {
        anchors.centerIn: parent
        visible: page.found.length === 0
        text: Programs.list.length === 0 ? qsTr("No programs found. Under \"Discover\" there is something to install.") : qsTr("Nothing is called like that.")
        color: Theme.quiet
    }
}
