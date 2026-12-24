import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal confirmRequested(string title, string text, string action, var callback)
    signal folderRequested(string path)
    readonly property var hints: [
        { key: "Enter", label: qsTr("Choose") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: Storage.counting ? qsTr("Counting …") : ""
    readonly property var system: Storage.volumes.find(v => v.kind === "system")
    readonly property real most: Storage.largest[0]?.size ?? 1
    onShownChanged: if (shown) look()
    function look(): void {
        Storage.refresh();
        Daemon.askLeftovers();
    }
    readonly property var spare: Daemon.leftovers
    Connections {
        target: Daemon
        function onCleaned(): void { page.look(); }
    }

    Column {
        id: disks
        anchors { left: parent.left; leftMargin: Theme.margin; top: parent.top; topMargin: 68 }
        width: 470
        spacing: Theme.gap
        Repeater {
            model: Storage.volumes.slice(0, 3)
            Panel {
                id: disk
                required property var modelData
                readonly property real used: 1 - modelData.free / modelData.total
                width: disks.width
                height: 82
                Glyph {
                    x: 16; y: 16
                    name: disk.modelData.kind === "network" ? "server" : disk.modelData.kind === "system" ? "drive" : "usb"
                    tone: Theme.accent
                    size: 24
                }
                DeckText {
                    anchors { left: parent.left; leftMargin: 52; right: room.left; rightMargin: 12; top: parent.top; topMargin: 17 }
                    text: disk.modelData.name || qsTr("This deck")
                    font.weight: Font.DemiBold
                }
                DeckText {
                    id: room
                    anchors { right: parent.right; rightMargin: 16; top: parent.top; topMargin: 18 }
                    text: qsTr("%1 of %2 free").arg(Fmt.bytes(disk.modelData.free)).arg(Fmt.bytes(disk.modelData.total))
                    color: Theme.quiet
                    font.pixelSize: 15
                }
                SlashMeter {
                    anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
                    height: 16
                    bars: 48
                    value: page.shown ? disk.used : 0
                }
            }
        }
        Panel {
            width: disks.width
            height: 422 - y
            Heading { x: 16; y: 12; text: qsTr("Largest in your folder") }
            ListView {
                id: largest
                anchors { fill: parent; topMargin: 46; leftMargin: 10; rightMargin: 10; bottomMargin: 8 }
                clip: true
                keyNavigationEnabled: false
                interactive: contentHeight > height
                boundsBehavior: Flickable.StopAtBounds
                model: Storage.largest
                delegate: Item {
                    id: line
                    required property var modelData
                    width: largest.width
                    height: 34
                    Rectangle {
                        anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                        width: parent.width * line.modelData.size / page.most
                        height: 28
                        radius: 5
                        color: Theme.raised
                    }
                    DeckText {
                        anchors { left: parent.left; leftMargin: 8; right: size.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                        text: line.modelData.name
                        font.pixelSize: 15
                    }
                    DeckText {
                        id: size
                        anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                        text: Fmt.bytes(line.modelData.size)
                        color: Theme.quiet
                        font.pixelSize: 15
                    }
                }
            }
            DeckText { anchors.centerIn: parent; visible: largest.count === 0; text: qsTr("Counting …"); color: Theme.quiet }
        }
    }

    Panel {
        anchors { left: disks.right; leftMargin: Theme.gap; right: parent.right; rightMargin: Theme.margin; top: disks.top }
        height: 422
        Heading { x: 16; y: 12; text: qsTr("Make room") }
        Column {
            id: rows
            x: 12; y: 46
            width: parent.width - 24
            spacing: leftBehind.visible ? 4 : 6

            component Rubbish: ActionRow {
                property real size: -1
                width: rows.width
                // One more has to fit.
                height: leftBehind.visible ? 58 : implicitHeight
                enabled: size > 1e6 && !Storage.counting && Daemon.appStatus.phase === "idle"
                value: size < 0 ? "…" : Fmt.bytes(size)
                action: qsTr("Delete")
            }
            Rubbish {
                label: qsTr("Trash")
                size: Storage.trash
                onRequested: page.confirmRequested(qsTr("Empty the trash?"), qsTr("%1 are deleted for good.").arg(value), qsTr("Delete"), () => Storage.emptyTrash())
            }
            Rubbish {
                label: qsTr("Installation files")
                detail: qsTr("Already installed, only for repairs")
                size: page.spare.downloads ?? -1
                enabled: Daemon.connected && size > 1e6 && Daemon.appStatus.phase === "idle"
                onRequested: page.confirmRequested(qsTr("Delete the installation files?"), qsTr("%1 become free. The programs stay installed.").arg(value), qsTr("Delete"),
                    () => Daemon.carryOut({ do: "clean", what: "downloads" }))
            }
            Rubbish {
                label: qsTr("Unused packages")
                detail: qsTr("Came with others, nobody needs them now")
                size: page.spare.orphans ?? -1
                enabled: Daemon.connected && size > 0 && Daemon.appStatus.phase === "idle"
                onRequested: {
                    const names = page.spare.names;
                    page.confirmRequested(qsTr("Remove %n package(s)?", "", names.length), names.slice(0, 18).join(", ") + (names.length > 18 ? " …" : ""), qsTr("Remove"),
                        () => Daemon.carryOut({ do: "clean", what: "orphans" }));
                }
            }
            Rubbish {
                id: leftBehind
                label: qsTr("Settings of removed packages")
                detail: count === 1 ? qsTr("One package left some behind") : qsTr("%1 packages left some behind").arg(count)
                readonly property int count: page.spare.settings?.length ?? 0
                size: count
                value: ""
                visible: count > 0
                enabled: Daemon.connected && Daemon.appStatus.phase === "idle"
                onRequested: {
                    const names = page.spare.settings;
                    page.confirmRequested(qsTr("Delete the settings?"), names.slice(0, 14).join(", ") + (names.length > 14 ? " …" : "") + "\n\n" + qsTr("Whoever installs one of them again starts from the beginning."), qsTr("Delete"),
                        () => Daemon.carryOut({ do: "clean", what: "settings" }));
                }
            }
            Rubbish {
                label: qsTr("Old system messages")
                detail: qsTr("The latest 64 MB stay")
                size: page.spare.log ?? -1
                enabled: Daemon.connected && size > 1e6 && Daemon.appStatus.phase === "idle"
                onRequested: page.confirmRequested(qsTr("Delete old system messages?"), qsTr("%1 become free. Older troubles can no longer be looked up.").arg(value), qsTr("Delete"),
                    () => Daemon.carryOut({ do: "clean", what: "log" }))
            }
            Rubbish {
                label: qsTr("Previews of pictures")
                detail: qsTr("They come back when they are needed")
                size: Storage.thumbnails
                onRequested: Storage.dropThumbnails()
            }
        }
        DeckText {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            lineHeight: 1.2
            color: Theme.quiet
            font.pixelSize: 14
            text: Daemon.appStatus.phase === "cleaning" ? qsTr("Making room …") : ""
        }
    }
}
