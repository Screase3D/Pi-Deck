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
    // The rows are there as soon as they need their height.
    readonly property Item entry: list.count > 0 && list.contentHeight > 0 ? list.itemAtIndex(Math.max(0, list.last)) ?? up : up

    // Comes back to the row the user was in.
    function enter(path: string, from = ""): void {
        list.wanted = from;
        list.last = 0;
        list.seen = false;
        folder.path = path;
        if (active)
            aim(0);
    }
    // The row that gets the focus as soon as it is there. A folder takes a
    // moment to be read, and its rows are made another moment later.
    property int goal: -1
    property int tries: 0
    function aim(row: int): void {
        goal = Math.max(0, row);
        tries = 0;
        reach();
    }
    // To the row used last, or the one that has taken its place.
    function land(): void {
        up.forceActiveFocus();
        aim(list.last);
    }
    function reach(): void {
        if (goal < 0)
            return;
        // Only from the button at the top or from nowhere. Somebody who is
        // somewhere else by now stays there.
        const focused = Window.activeFocusItem;
        const free = !focused || focused === up || !focused.activeFocusOnTab;
        // The rows of the folder as it was before are still in the list until
        // it has been laid out again. They have no number any more.
        if (free)
            list.forceLayout();
        const index = Math.min(goal, list.count - 1);
        const row = free && index >= 0 ? list.itemAtIndex(index) : null;
        if (row && row.index === index) {
            goal = -1;
            row.forceActiveFocus();
        } else if (folder.loading || ++tries < 80) {
            again.restart();
        } else {
            goal = -1;
        }
    }
    Timer { id: again; interval: 25; onTriggered: pane.reach() }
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
            const row = list.wanted === "" ? -1 : find(list.wanted);
            list.wanted = "";
            if (row >= 0) {
                list.last = row;
                list.positionViewAtIndex(row, GridView.Center);
                if (pane.active)
                    pane.aim(row);
            }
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
            onActiveFocusChanged: if (activeFocus && !list.seen && pane.goal < 0) pane.aim(list.last)
            onClicked: {
                pane.activated();
                pane.upRequested();
            }
        }
        Item {
            id: place
            anchors { left: up.right; right: room.text ? room.left : view.left; rightMargin: 10; top: parent.top; bottom: parent.bottom }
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
            anchors { right: view.left; rightMargin: 6; verticalCenter: parent.verticalCenter }
            text: folder.free >= 0 && !folder.trash ? qsTr("%1 free").arg(Fmt.bytes(folder.free)) : ""
            color: Theme.quiet
            font.pixelSize: 14
        }
        DeckButton {
            id: view
            anchors { right: parent.right; rightMargin: 5; verticalCenter: parent.verticalCenter }
            width: 44; height: 42
            padding: 0
            icon: Prefs.fileTiles ? "list" : "grid"
            color: "transparent"
            border.width: 0
            Accessible.name: Prefs.fileTiles ? qsTr("Show as a list") : qsTr("Show as tiles")
            onClicked: Prefs.fileTiles = !Prefs.fileTiles
        }
        Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: 1; color: Theme.line }
    }
    // Lines are tiles as wide as the pane.
    GridView {
        id: list
        readonly property bool tiles: Prefs.fileTiles
        readonly property int columns: tiles ? Math.max(1, Math.floor(width / 112)) : 1
        cellWidth: Math.floor(width / columns)
        cellHeight: tiles ? 122 : 48
        onTilesChanged: Qt.callLater(() => positionViewAtIndex(Math.max(0, last), GridView.Contain))
        // Name to look for once the folder is read, and the row used last.
        property string wanted
        property int last: 0
        // The user has been in one of the rows of this folder.
        property bool seen: false
        anchors { left: parent.left; right: parent.right; top: head.bottom; bottom: parent.bottom; margins: 1 }
        clip: true
        model: folder
        keyNavigationEnabled: false
        // Its current item would take the focus by itself, and which one that
        // is after a change of the folder nobody can tell.
        currentIndex: -1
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
            required property var time
            required property string path
            required property bool chosen
            required property string origin
            readonly property bool tile: list.tiles
            // A dot stands for none, see `thumbs.cpp`.
            readonly property bool pictured: thumb.status === Image.Ready && thumb.implicitWidth > 1
            width: list.cellWidth
            height: list.cellHeight
            radius: tile ? Theme.buttonRadius : 0
            color: chosen ? Theme.accent : tap.down ? Theme.raised : "transparent"
            activeFocusOnTab: true
            readonly property int focusMargin: -3
            Accessible.role: Accessible.ListItem
            Accessible.name: name
            Accessible.checked: chosen
            Accessible.onPressAction: pane.press(index)
            onActiveFocusChanged: {
                // Rows of the folder before may get it once more on their way.
                if (activeFocus && index >= 0 && index < list.count) {
                    list.seen = true;
                    pane.goal = -1;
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
            // What a picture or a film shows.
            Image {
                id: thumb
                readonly property bool wanted: ["image", "video"].includes(row.kind) && !row.folder
                x: row.tile ? (row.width - width) / 2 : 8
                y: row.tile ? 8 : (row.height - height) / 2
                width: row.tile ? row.width - 16 : 38
                height: row.tile ? 72 : 38
                visible: row.pictured
                opacity: row.chosen ? 0.45 : 1
                asynchronous: true
                fillMode: row.tile ? Image.PreserveAspectFit : Image.PreserveAspectCrop
                clip: !row.tile
                smooth: true
                mipmap: true
                source: wanted ? "image://thumb/" + encodeURIComponent(row.path) + "?" + Number(row.time) : ""
            }
            Glyph {
                id: glyph
                x: row.tile ? (row.width - width) / 2 : 16
                y: row.tile ? 8 + (72 - height) / 2 : (row.height - height) / 2
                visible: !row.pictured || row.chosen || row.kind === "video" && row.tile
                name: row.chosen ? "check" : row.pictured ? "play" : { folder: "folder", image: "image", music: "music", video: "video", archive: "archive", code: "code", text: "text", game: "game" }[row.kind] ?? "file"
                tone: row.chosen ? Theme.accentText : row.pictured ? "#FFFFFF" : row.folder ? Theme.accent : Theme.quiet
                size: row.tile ? row.pictured ? 30 : 46 : 22
            }
            DeckText {
                x: row.tile ? 6 : 54
                y: row.tile ? 84 : (row.height - height) / 2
                width: row.tile ? row.width - 12 : size.x - x - 10
                horizontalAlignment: row.tile ? Text.AlignHCenter : Text.AlignLeft
                text: row.name
                color: row.chosen ? Theme.accentText : Theme.text
                font.pixelSize: row.tile ? 13 : 16
                elide: row.tile ? Text.ElideRight : Text.ElideMiddle
                wrapMode: row.tile ? Text.Wrap : Text.NoWrap
                maximumLineCount: row.tile ? 2 : 1
            }
            DeckText {
                id: size
                visible: !row.tile
                anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
                text: row.origin ? row.origin.split("/").slice(-2, -1)[0] || "/" : row.folder ? "" : Fmt.bytes(row.size)
                color: row.chosen ? Theme.accentText : Theme.quiet
                font.pixelSize: 14
                font.weight: Font.Medium
            }
            Rectangle { visible: !row.tile; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line; opacity: 0.5 }
            Tap {
                id: tap
                onHit: {
                    row.forceActiveFocus();
                    pane.activated();
                    // The icon is a shortcut for choosing.
                    if (!row.tile && point.position.x < 52)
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
