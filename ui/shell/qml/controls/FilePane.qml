import QtQuick
import PiDeck

// One side of the file manager.
Rectangle {
    id: pane

    property alias path: folder.path
    readonly property alias folder: folder
    // Name of the place the path begins with, and what comes after it.
    property string title
    // The side the buttons are about.
    property bool active: false
    signal activated
    signal placesRequested
    signal opened(string path)
    signal upRequested
    readonly property Item entry: list.count > 0 ? list.itemAtIndex(Math.max(0, list.last)) ?? up : up

    // Comes back to the row the user was in.
    function enter(path: string, from = ""): void {
        list.wanted = from;
        list.last = 0;
        folder.path = path;
    }
    function press(row: int): void {
        const item = folder.at(row);
        if (item.path === undefined)
            return;
        list.last = row;
        if (folder.chosen > 0 || folder.trash)
            folder.toggle(row);
        else if (item.folder)
            enter(item.path);
        else
            opened(item.path);
    }

    radius: Theme.radius
    color: Theme.surface
    border.color: active ? Theme.accent : Theme.line
    Behavior on border.color { ColorAnimation { duration: Theme.quick } }

    Folder {
        id: folder
        onListed: {
            if (list.wanted === "")
                return;
            const row = find(list.wanted);
            list.wanted = "";
            if (row < 0)
                return;
            list.last = row;
            list.positionViewAtIndex(row, ListView.Center);
            if (Navigator.keyboard && pane.active)
                Qt.callLater(() => list.itemAtIndex(row)?.forceActiveFocus());
        }
    }
    Item {
        id: head
        width: parent.width
        height: 50
        DeckButton {
            id: up
            anchors { left: parent.left; leftMargin: 5; verticalCenter: parent.verticalCenter }
            width: 44; height: 42
            padding: 0
            icon: "up"
            color: "transparent"
            border.width: 0
            Accessible.name: qsTr("One folder up")
            onClicked: {
                pane.activated();
                pane.upRequested();
            }
        }
        Item {
            id: place
            anchors { left: up.right; right: room.left; rightMargin: 10; top: parent.top; bottom: parent.bottom }
            activeFocusOnTab: true
            readonly property int focusMargin: -5
            readonly property int radius: 8
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Places, now %1").arg(pane.title)
            Keys.onReturnPressed: pane.placesRequested()
            Keys.onEnterPressed: pane.placesRequested()
            DeckText {
                id: label
                anchors { left: parent.left; leftMargin: 8; verticalCenter: parent.verticalCenter }
                width: Math.min(implicitWidth, parent.width - 34)
                // The end says more than the beginning.
                elide: Text.ElideLeft
                text: pane.title
                font.family: Theme.display
                font.weight: Font.Bold
                font.pixelSize: 16
            }
            Glyph { anchors { left: label.right; leftMargin: 5; verticalCenter: parent.verticalCenter } name: "lower"; tone: Theme.quiet; size: 18 }
            Tap {
                onHit: {
                    pane.activated();
                    pane.placesRequested();
                }
            }
        }
        DeckText {
            id: room
            anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
            text: folder.free >= 0 && !folder.trash ? qsTr("%1 free").arg(Fmt.bytes(folder.free)) : ""
            color: Theme.quiet
            font.pixelSize: 14
        }
        Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: 1; color: Theme.line }
    }
    ListView {
        id: list
        // Name to look for once the folder is read, and the row used last.
        property string wanted
        property int last: 0
        anchors { left: parent.left; right: parent.right; top: head.bottom; bottom: parent.bottom; margins: 1 }
        clip: true
        model: folder
        keyNavigationEnabled: false
        cacheBuffer: 600
        reuseItems: false
        boundsBehavior: Flickable.StopAtBounds
        delegate: Rectangle {
            id: row
            required property int index
            required property string name
            required property bool folder
            required property real size
            required property string kind
            required property bool chosen
            required property string origin
            width: list.width
            height: 48
            color: chosen ? Theme.accent : tap.down ? Theme.raised : "transparent"
            activeFocusOnTab: true
            readonly property int focusMargin: -3
            Accessible.role: Accessible.ListItem
            Accessible.name: name
            Accessible.checked: chosen
            Accessible.onPressAction: pane.press(index)
            onActiveFocusChanged: {
                if (activeFocus) {
                    list.last = index;
                    pane.activated();
                }
            }
            Keys.onPressed: event => {
                if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && !event.isAutoRepeat)
                    pane.press(index);
                else if (event.key === Qt.Key_Space && !event.isAutoRepeat)
                    pane.folder.toggle(index);
                else
                    return;
                event.accepted = true;
            }
            Glyph {
                id: glyph
                anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter }
                name: row.chosen ? "check" : { folder: "folder", image: "image", music: "music", video: "video", archive: "archive", code: "code", text: "text", game: "game" }[row.kind] ?? "file"
                tone: row.chosen ? Theme.accentText : row.folder ? Theme.accent : Theme.quiet
                size: 22
            }
            DeckText {
                anchors { left: glyph.right; leftMargin: 12; right: size.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
                text: row.name
                color: row.chosen ? Theme.accentText : Theme.text
                font.pixelSize: 16
                elide: Text.ElideMiddle
            }
            DeckText {
                id: size
                anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
                text: row.origin ? row.origin.split("/").slice(-2, -1)[0] || "/" : row.folder ? "" : Fmt.bytes(row.size)
                color: row.chosen ? Theme.accentText : Theme.quiet
                font.pixelSize: 14
                font.weight: Font.Medium
            }
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line; opacity: 0.5 }
            Tap {
                id: tap
                onHit: {
                    row.forceActiveFocus();
                    pane.activated();
                    // The icon is a shortcut for choosing.
                    if (point.position.x < 52)
                        pane.folder.toggle(row.index);
                    else
                        pane.press(row.index);
                }
                onLongPressed: {
                    if (reached) {
                        pane.activated();
                        pane.folder.toggle(row.index);
                    }
                }
            }
        }
    }
    DeckText {
        anchors { centerIn: parent; verticalCenterOffset: 20 }
        width: parent.width - 60
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        elide: Text.ElideNone
        visible: list.count === 0
        color: Theme.quiet
        text: {
            switch (folder.problem) {
            case "missing": return qsTr("This folder is not there any more.");
            case "forbidden": return qsTr("This folder belongs to somebody else.");
            case "slow": return qsTr("No answer yet. Is the other computer on and the network there?");
            }
            return folder.loading ? qsTr("Reading …") : folder.trash ? qsTr("The trash is empty.") : qsTr("Nothing in here.");
        }
    }
}
