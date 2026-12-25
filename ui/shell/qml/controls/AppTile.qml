import QtQuick
import PiDeck

Rectangle {
    id: tile

    property var program: ({})
    property bool selected: false
    property bool running: false
    property bool pinned: false
    property int iconSize: 64
    signal activated
    signal held

    radius: Theme.radius
    color: Theme.tone(program.name ?? "")
    border.color: selected ? Theme.text : "transparent"
    border.width: 3
    activeFocusOnTab: true
    readonly property int focusMargin: 5
    Accessible.role: Accessible.Button
    Accessible.name: program.name ?? ""
    Accessible.onPressAction: tile.activated()

    Keys.onPressed: event => {
        if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
            event.accepted = true;
            tile.activated();
        } else if (event.key === Qt.Key_F && !event.isAutoRepeat) {
            event.accepted = true;
            tile.held();
        }
    }

    Image {
        id: cover
        anchors { fill: parent; margins: 3 }
        source: tile.program.cover ?? ""
        sourceSize: Qt.size(0, height * 2)
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        visible: status === Image.Ready
        Rectangle {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            height: 56
            gradient: Gradient {
                GradientStop { position: 0; color: "transparent" }
                GradientStop { position: 1; color: Qt.rgba(0, 0, 0, 0.8) }
            }
        }
    }
    ProgramIcon {
        visible: !cover.visible
        anchors { horizontalCenter: parent.horizontalCenter; verticalCenter: parent.verticalCenter; verticalCenterOffset: -14 }
        width: tile.iconSize
        height: tile.iconSize
        program: tile.program
    }
    // Something of it is open.
    Rectangle {
        anchors { right: parent.right; top: parent.top; margins: 12 }
        width: 10; height: 10; radius: 5
        visible: tile.running
        color: Theme.accent
        border.color: Theme.ground
    }
    DeckText {
        anchors { left: parent.left; top: parent.top; margins: 9 }
        visible: tile.pinned
        // The number that starts it together with Super.
        readonly property int number: Desk.alone ? Prefs.pinned.indexOf(tile.program.id ?? "") + 1 : 0
        text: number > 0 && number < 10 ? "★ " + number : "★"
        color: Theme.night.accentLight
        font.pixelSize: 16
        Accessible.name: qsTr("Pinned")
    }
    DeckText {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 10 }
        horizontalAlignment: Text.AlignHCenter
        text: tile.program.name ?? ""
        color: Theme.onTone
        font.pixelSize: 15
        font.weight: Font.DemiBold
    }
    Tap {
        onLongPressed: if (reached) tile.held()
        onHit: {
            tile.forceActiveFocus();
            tile.activated();
        }
    }
}
