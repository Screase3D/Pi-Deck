import QtQuick
import PiDeck

// Uninstalls what a handheld does not need, and anything else.
Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal openRequested(string id)
    signal noticeRequested(string text)
    signal confirmRequested(string title, string text, string action, var callback)
    readonly property var hints: [
        { key: "Enter", label: qsTr("Choose") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: qsTr("The history takes everything back")
    property Item entry: null

    // `group` for what is hardly needed, `program` and `package`.
    property string kind: "group"
    property var picked: []
    // Waiting for apt to say what else would go.
    property bool asking: false
    property bool loaded: false
    readonly property bool german: Qt.locale().name.startsWith("de")
    readonly property var all: Daemon.programs
    readonly property var items: all.filter(p => p.kind === kind).sort((a, b) => b.size - a.size)
    readonly property var chosen: all.filter(p => picked.includes(p.id))
    readonly property real sum: chosen.reduce((sum, p) => sum + p.size, 0)
    readonly property var job: Daemon.appStatus
    readonly property bool working: job.phase !== undefined && job.phase !== "idle"

    onShownChanged: {
        if (!shown)
            return;
        Daemon.loadPrograms();
        Daemon.askLeftovers();
    }
    function nameOf(item: var): string { return (german ? item.name_de : item.name) ?? ""; }
    function toggle(id: string): void {
        picked = picked.includes(id) ? picked.filter(other => other !== id) : picked.concat([id]);
    }
    // Comes from the page of a program, maybe before the list is there.
    property string wanted
    function mark(program: string): void {
        wanted = program;
        if (loaded)
            find();
    }
    function find(): void {
        const program = wanted;
        if (program === "")
            return;
        wanted = "";
        const item = all.find(p => p.kind !== "group" && p.entries.includes(program + ".desktop"));
        if (!item) {
            noticeRequested(qsTr("The deck needs this one, or it did not come as a package."));
            return;
        }
        kind = item.kind;
        picked = [item.id];
        Qt.callLater(() => list.positionViewAtIndex(page.items.findIndex(p => p.id === item.id), ListView.Center));
    }
    function remove(): void {
        asking = true;
        Daemon.previewRemoval(picked);
    }
    Connections {
        target: Daemon
        function onProgramsChanged(): void {
            page.loaded = true;
            page.picked = page.picked.filter(id => page.all.some(p => p.id === id));
            page.find();
        }
        function onRemovalPreviewed(removal: var): void {
            if (!page.asking)
                return;
            page.asking = false;
            if (!page.shown)
                return;
            if (removal.blocked.length > 0) {
                page.noticeRequested(qsTr("This does not work, the deck still needs: %1").arg(removal.blocked.join(", ")));
                return;
            }
            const ids = page.picked;
            const names = page.chosen.map(p => page.nameOf(p));
            const lines = [];
            if (names.length > 1)
                lines.push(names.slice(0, 8).join(", ") + (names.length > 8 ? " …" : ""));
            if (removal.also.length > 0)
                lines.push(qsTr("These do not work without it and go along: %1").arg(removal.also.slice(0, 8).join(", ") + (removal.also.length > 8 ? " …" : "")));
            const count = removal.packages.length;
            lines.push((count > 1 ? qsTr("%1 packages, %2 become free.").arg(count).arg(Fmt.bytes(removal.frees)) : qsTr("%1 become free.").arg(Fmt.bytes(removal.frees)))
                + " " + qsTr("Your own files stay, and the history brings everything back."));
            page.confirmRequested(names.length === 1 ? qsTr("Remove %1?").arg(names[0]) : qsTr("Remove %1 programs?").arg(names.length), lines.join("\n\n"), qsTr("Remove"),
                () => Daemon.carryOut({ do: "uninstall", ids: ids }));
        }
        function onFailed(action: string): void { page.asking = false; }
    }

    Segmented {
        anchors { right: parent.right; rightMargin: Theme.margin }
        y: 10
        padding: 16
        options: [
            { value: "group", label: qsTr("Hardly needed") },
            { value: "program", label: qsTr("Programs") },
            { value: "package", label: qsTr("Packages") }
        ]
        current: page.kind
        onPicked: value => {
            page.kind = value;
            list.positionViewAtBeginning();
        }
    }
    ListView {
        id: list
        anchors { left: parent.left; leftMargin: Theme.margin - 6; right: side.left; rightMargin: Theme.gap - 6; top: parent.top; topMargin: 62; bottom: parent.bottom }
        topMargin: 6
        bottomMargin: 12
        spacing: 8
        clip: true
        keyNavigationEnabled: false
        boundsBehavior: Flickable.StopAtBounds
        cacheBuffer: 2000
        // Counts, so that the focus stays when something is ticked.
        model: page.items.length
        delegate: Item {
            id: line
            required property int index
            readonly property var one: page.items[index] ?? ({ id: "", name: "", name_de: "", about: "", about_de: "", entries: [], size: 0, kind: "" })
            readonly property var why: Fmt.why(one.why ?? "")
            width: list.width
            height: 62
            // The same as on the page of the programs.
            readonly property url icon: {
                for (const file of one.entries) {
                    const program = Programs.list.find(p => p.id + ".desktop" === file);
                    if (program && String(program.icon))
                        return program.icon;
                }
                return "";
            }
            PickRow {
                id: row
                Component.onCompleted: if (line.index === 0) page.entry = row
                x: 6
                width: parent.width - 12
                label: page.nameOf(line.one)
                detail: line.one.kind === "group" ? line.why.text : (page.german ? line.one.about_de : line.one.about)
                value: Fmt.bytes(line.one.size)
                picture: line.icon
                symbol: line.one.kind === "group" ? line.why.icon : line.one.kind === "package" ? "terminal" : "grid"
                on: page.picked.includes(line.one.id)
                enabled: Daemon.connected && !page.working
                onToggled: page.toggle(line.one.id)
            }
        }
    }
    DeckText {
        anchors.centerIn: list
        width: list.width - 80
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        elide: Text.ElideNone
        visible: page.items.length === 0
        color: Theme.quiet
        text: !Daemon.connected ? qsTr("The system service does not answer.") : !page.loaded ? qsTr("Counting …")
            : page.kind === "group" ? qsTr("Nothing to clear out, the deck is lean.") : qsTr("Nothing here.")
    }

    Column {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: parent.top; topMargin: 68 }
        width: 320
        spacing: Theme.gap
        Panel {
            width: parent.width
            height: choice.height + 32
            Column {
                id: choice
                x: 16; y: 16
                width: parent.width - 32
                spacing: 10
                Heading {
                    width: parent.width
                    font.pixelSize: 19
                    text: page.working ? qsTr("One moment …") : page.chosen.length === 0 ? qsTr("Nothing chosen") : page.chosen.length === 1 ? page.nameOf(page.chosen[0]) : qsTr("%1 chosen").arg(page.chosen.length)
                }
                DeckText {
                    width: parent.width
                    // The button below stays where it is.
                    height: Math.max(implicitHeight, 42)
                    wrapMode: Text.Wrap
                    elide: Text.ElideNone
                    lineHeight: 1.2
                    color: Theme.quiet
                    font.pixelSize: 15
                    text: page.chosen.length === 0 ? qsTr("Tick what may go. Before anything happens you see what else goes along.")
                                                   : qsTr("At least %1 become free.").arg(Fmt.bytes(page.sum))
                }
                DeckButton {
                    objectName: "uninstall"
                    width: parent.width
                    height: 50
                    primary: true
                    enabled: Daemon.connected && page.chosen.length > 0 && !page.asking && !page.working
                    text: page.asking ? qsTr("Asking apt …") : qsTr("Remove …")
                    onClicked: page.remove()
                }
                DeckButton {
                    objectName: "all"
                    width: parent.width
                    height: 50
                    visible: page.kind === "group" && page.items.length > 0 || page.chosen.length > 0
                    enabled: !page.working
                    text: page.chosen.length > 0 ? qsTr("Choose nothing") : qsTr("Choose all")
                    onClicked: page.picked = page.chosen.length > 0 ? [] : page.items.map(p => p.id)
                }
            }
        }
        Panel {
            id: rest
            readonly property real size: (Daemon.leftovers.downloads ?? 0) + (Daemon.leftovers.orphans ?? 0) + (Daemon.leftovers.log ?? 0)
            width: parent.width
            height: others.height + 32
            visible: size > 1e6
            Column {
                id: others
                x: 16; y: 14
                width: parent.width - 32
                spacing: 8
                Heading { text: qsTr("Leftovers"); font.pixelSize: 19 }
                DeckText {
                    width: parent.width
                    wrapMode: Text.Wrap
                    elide: Text.ElideNone
                    lineHeight: 1.2
                    color: Theme.quiet
                    font.pixelSize: 15
                    text: qsTr("Installation files, unused packages and old messages: %1").arg(Fmt.bytes(rest.size))
                }
                DeckButton {
                    width: parent.width
                    height: 50
                    icon: "drive"
                    enabled: page.loaded
                    text: qsTr("Go to the storage")
                    onClicked: page.openRequested("storage")
                }
            }
        }
    }
}
