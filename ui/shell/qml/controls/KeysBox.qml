import QtQuick
import PiDeck

// Every key the deck listens to.
Item {
    id: box

    property bool shown: false
    // The window the user came from, 0 without one.
    property int origin: 0
    signal closed

    function open(): void {
        shown = true;
        opacity = 1;
        done.forceActiveFocus();
    }
    function close(): void {
        if (!shown)
            return;
        shown = false;
        opacity = 0;
        const back = origin;
        origin = 0;
        closed();
        if (back)
            Desk.activate(back);
    }

    readonly property string space: qsTr("Space")
    readonly property var everywhere: [
        { key: "Super", label: qsTr("Pi-Deck and back") },
        { key: "Super " + space, label: qsTr("Search") },
        { key: "Super A", label: qsTr("Quick menu") },
        { key: "Super 1 … 9", label: qsTr("Pinned program") },
        { key: "Super V", label: qsTr("Clipboard") },
        { key: "Super .", label: qsTr("Emojis and characters") },
        { key: "Super ← →", label: qsTr("Side by side") },
        { key: "Super ↑", label: qsTr("Whole screen") },
        { key: "Super ↓", label: qsTr("Small in a corner") },
        { key: "Super + −", label: qsTr("Magnifier") },
        { key: "Super Tab", label: qsTr("Workspaces") },
        { key: qsTr("Ctrl Alt ← →"), label: qsTr("Next workspace") },
        { key: qsTr("… and Shift"), label: qsTr("Take the program along") },
        { key: "Alt Tab", label: qsTr("Next program") },
        { key: "Alt F4", label: qsTr("Close the program") },
        { key: "Super E", label: qsTr("Files") },
        { key: "Super C", label: qsTr("Code") },
        { key: "Super T", label: qsTr("Terminal") },
        { key: "Super I", label: qsTr("Settings") },
        { key: "Super D", label: qsTr("Day and timers") },
        { key: "Super K", label: qsTr("Keyboard on the screen") },
        { key: "Super P", label: qsTr("Picture of the screen") },
        { key: qsTr("Super Shift P"), label: qsTr("Cut out and draw") },
        { key: "Super R", label: qsTr("Record the screen") },
        { key: "Super O", label: qsTr("Readings") },
        { key: "Super L", label: qsTr("Lock") },
        { key: "Super H", label: qsTr("This list") }
    ]
    readonly property var inside: [
        { key: "← ↑ ↓ →", label: qsTr("Choose") },
        { key: "Enter", label: qsTr("Open") },
        { key: "Tab", label: qsTr("Next area") },
        { key: "Esc", label: qsTr("Back") },
        { key: "M", label: qsTr("Quick menu") },
        { key: "/", label: qsTr("Search") },
        { key: "F", label: qsTr("More, or pin") },
        { key: "F11", label: qsTr("Full screen") }
    ]

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.88 }
    MouseArea { anchors.fill: parent; enabled: box.shown; onClicked: box.close() }

    component Line: Item {
        required property var modelData
        width: parent.width
        height: 30
        Rectangle {
            id: cap
            anchors.verticalCenter: parent.verticalCenter
            width: 112; height: 26
            radius: 5
            color: Theme.raised
            border.color: Theme.line
            DeckText {
                anchors.centerIn: parent
                width: parent.width - 10
                horizontalAlignment: Text.AlignHCenter
                text: parent.parent.modelData.key
                font.family: Theme.display
                font.weight: Font.Medium
                font.pixelSize: 13
                fontSizeMode: Text.HorizontalFit
                minimumPixelSize: 10
            }
        }
        DeckText {
            anchors { left: cap.right; leftMargin: 10; right: parent.right; verticalCenter: parent.verticalCenter }
            text: parent.modelData.label
            color: Theme.quiet
            font.pixelSize: 15
        }
    }

    Panel {
        anchors.centerIn: parent
        scale: 0.96 + 0.04 * box.opacity
        width: Math.min(960, box.width - 32)
        height: 568
        MouseArea { anchors.fill: parent }
        Heading { id: head; x: 28; y: 14; text: Desk.alone || Session.simulated ? qsTr("Keys everywhere") : qsTr("Keys"); font.pixelSize: 22 }
        Grid {
            id: grid
            visible: Desk.alone || Session.simulated
            anchors { left: parent.left; leftMargin: 28; top: head.bottom; topMargin: 8 }
            width: (parent.width - 56) * 2 / 3
            columns: 2
            flow: Grid.TopToBottom
            rows: Math.ceil(box.everywhere.length / 2)
            columnSpacing: 20
            rowSpacing: 6
            Repeater {
                model: box.everywhere
                Item {
                    required property var modelData
                    width: (grid.width - grid.columnSpacing) / 2
                    height: 30
                    Line { modelData: parent.modelData }
                }
            }
        }
        Heading { anchors { left: own.left; verticalCenter: head.verticalCenter } visible: grid.visible; text: qsTr("In Pi-Deck"); font.pixelSize: 22 }
        Column {
            id: own
            x: grid.visible ? grid.x + grid.width + 28 : 28
            anchors.top: grid.top
            width: parent.width - x - 24
            spacing: 6
            Repeater { model: box.inside; Line {} }
        }
        DeckButton {
            id: done
            anchors { right: parent.right; bottom: parent.bottom; margins: 20 }
            height: 48
            text: qsTr("Close")
            onClicked: box.close()
        }
    }
}
