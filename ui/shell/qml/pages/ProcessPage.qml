import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    readonly property var hints: [
        { key: "Enter", label: qsTr("Quit") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: qsTr("Only your own programs can be ended")
    signal confirmRequested(string title, string text, string action, var callback)

    Processes {
        id: processes
        active: page.shown
        onListChanged: page.sync()
    }
    // One row per process, so that rows change places instead of flickering.
    ListModel { id: rows }
    function sync(): void {
        const wanted = processes.list;
        for (let i = 0; i < wanted.length; ++i) {
            const item = wanted[i];
            let at = i;
            while (at < rows.count && rows.get(at).pid !== item.pid)
                ++at;
            const entry = { pid: item.pid, started: String(item.started), name: item.name, cpu: item.cpu, memory: item.memory, own: item.own };
            if (at === rows.count) {
                rows.insert(i, entry);
            } else {
                if (at !== i)
                    rows.move(at, i, 1);
                rows.set(i, entry);
            }
        }
        if (rows.count > wanted.length)
            rows.remove(wanted.length, rows.count - wanted.length);
    }

    // The head of a column, the list is sorted by the bright one.
    component Head: Item {
        id: column
        required property string label
        required property bool memory
        readonly property bool active: processes.byMemory === memory
        readonly property int focusMargin: 0
        readonly property int radius: 5
        width: 90
        height: 44
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.name: label
        Accessible.checked: active
        Keys.onReturnPressed: processes.byMemory = memory
        Keys.onEnterPressed: processes.byMemory = memory
        DeckText {
            id: title
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            text: column.label
            color: column.active ? Theme.accent : Theme.quiet
            font.pixelSize: 15
            font.weight: Font.DemiBold
        }
        Glyph {
            anchors { right: title.left; rightMargin: 5; verticalCenter: parent.verticalCenter }
            size: 14
            visible: column.active
            name: "lower"
            tone: Theme.accent
        }
        Tap { onHit: processes.byMemory = column.memory }
    }

    Panel {
        anchors { left: parent.left; right: parent.right; margins: Theme.margin; top: parent.top; topMargin: 68 }
        height: 422
        DeckText {
            x: 17
            height: 44
            verticalAlignment: Text.AlignVCenter
            text: qsTr("Program")
            color: Theme.quiet
            font.pixelSize: 15
        }
        // Above the numbers of the list below.
        Head { id: ram; anchors { right: parent.right; rightMargin: 147 } label: qsTr("RAM"); memory: true }
        Head { anchors.right: ram.left; label: qsTr("CPU"); memory: false }
        ListView {
            id: list
            anchors { fill: parent; margins: 1; topMargin: 44 }
            clip: true
            keyNavigationEnabled: false
            cacheBuffer: 2000
            model: rows
            move: Transition { NumberAnimation { properties: "y"; duration: Theme.slow; easing.type: Easing.OutCubic } }
            moveDisplaced: Transition { NumberAnimation { properties: "y"; duration: Theme.slow; easing.type: Easing.OutCubic } }
            displaced: Transition { NumberAnimation { properties: "y"; duration: Theme.slow; easing.type: Easing.OutCubic } }
            add: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.slow } }
            delegate: Item {
                id: row
                required property int index
                required property int pid
                required property string started
                required property string name
                required property real cpu
                required property int memory
                required property bool own
                width: list.width
                height: 54
                Rectangle { x: 16; width: parent.width - 32; height: 1; color: Theme.line }
                DeckText {
                    id: title
                    x: 16
                    width: 250
                    anchors.verticalCenter: parent.verticalCenter
                    text: row.name
                    font.pixelSize: 17
                    font.weight: Font.DemiBold
                }
                SlashMeter {
                    anchors { left: title.right; leftMargin: 12; right: share.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
                    height: 18
                    value: processes.byMemory ? row.memory / Math.max(1, Daemon.snapshot.memory?.total_mb ?? 8192) : row.cpu / 100
                }
                DeckText {
                    id: share
                    anchors { right: size.left; verticalCenter: parent.verticalCenter }
                    width: 80
                    horizontalAlignment: Text.AlignRight
                    text: Fmt.unit(row.cpu, 1, "%")
                    font.family: Theme.display
                    font.weight: Font.Bold
                    font.pixelSize: 15
                }
                DeckText {
                    id: size
                    anchors { right: quit.left; rightMargin: 20; verticalCenter: parent.verticalCenter }
                    width: 90
                    horizontalAlignment: Text.AlignRight
                    text: Fmt.unit(row.memory, 0, "MB")
                    color: Theme.quiet
                    font.family: Theme.display
                    font.pixelSize: 15
                }
                DeckButton {
                    id: quit
                    height: 44
                    anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
                    width: 110
                    padding: 0
                    text: qsTr("Quit")
                    enabled: row.own
                    onClicked: {
                        const pid = row.pid, started = row.started, name = row.name;
                        page.confirmRequested(qsTr("Quit %1?").arg(name), qsTr("Anything it has not saved is lost."), qsTr("Quit"), () => processes.stop(pid, started));
                    }
                }
            }
        }
    }
}
