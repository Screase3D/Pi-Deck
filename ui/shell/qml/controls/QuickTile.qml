import QtQuick
import PiDeck

// A switch with its state in words, for the quick menu.
Rectangle {
    id: tile

    property string label
    property string stateText
    property bool on: false
    signal toggled

    implicitHeight: 60
    radius: Theme.radius
    color: on ? Theme.accent : Theme.raised
    border.color: Theme.line
    border.width: on ? 0 : 1
    opacity: enabled ? 1 : 0.45
    scale: tap.pressed ? 0.96 : 1
    activeFocusOnTab: true

    Behavior on color { ColorAnimation { duration: Theme.normal } }
    Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }

    Accessible.role: Accessible.CheckBox
    Accessible.name: label + ", " + stateText
    Accessible.checked: on
    Accessible.onToggleAction: tile.toggled()

    Keys.onPressed: event => {
        if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
            event.accepted = true;
            tile.toggled();
        }
    }
    Column {
        anchors { left: parent.left; right: parent.right; margins: 12; verticalCenter: parent.verticalCenter }
        spacing: 1
        DeckText {
            width: parent.width
            text: tile.label
            color: tile.on ? Theme.accentText : Theme.text
            font.pixelSize: 15
            font.weight: Font.DemiBold
        }
        DeckText {
            width: parent.width
            text: tile.stateText
            color: tile.on ? Theme.accentText : Theme.quiet
            font.pixelSize: 13
        }
    }
    TapHandler {
        id: tap
        onTapped: {
            tile.forceActiveFocus();
            tile.toggled();
        }
    }
}
