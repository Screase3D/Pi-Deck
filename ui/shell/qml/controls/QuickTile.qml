import QtQuick
import PiDeck

// A switch with an icon and its state in words, for the quick menu.
Rectangle {
    id: tile

    property string icon
    property string label
    // Replaces the label as long as there is something to say.
    property string stateText
    property bool on: false
    signal toggled
    signal held

    implicitHeight: 64
    radius: Theme.radius
    color: on ? Theme.accent : Theme.raised
    border.color: Theme.line
    border.width: on ? 0 : 1
    opacity: enabled ? 1 : 0.45
    scale: tap.down ? 0.95 : 1
    activeFocusOnTab: true

    Behavior on color { ColorAnimation { duration: Theme.normal } }
    Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }

    Accessible.role: Accessible.CheckBox
    Accessible.name: label + (stateText ? ", " + stateText : "")
    Accessible.checked: on
    Accessible.onToggleAction: tile.toggled()

    Keys.onPressed: event => {
        if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
            event.accepted = true;
            tile.toggled();
        }
    }
    Glyph {
        anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 10 }
        size: 24
        name: tile.icon
        tone: tile.on ? Theme.accentText : Theme.text
    }
    DeckText {
        anchors { left: parent.left; right: parent.right; margins: 5; bottom: parent.bottom; bottomMargin: 7 }
        horizontalAlignment: Text.AlignHCenter
        text: tile.stateText || tile.label
        color: tile.on ? Theme.accentText : Theme.text
        font.pixelSize: 13
        font.weight: Font.DemiBold
    }
    Tap {
        id: tap
        onLongPressed: if (reached) tile.held()
        onHit: {
            tile.forceActiveFocus();
            tile.toggled();
        }
    }
}
