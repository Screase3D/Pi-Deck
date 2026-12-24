import QtQuick
import PiDeck

// A program to tick off in the first setup.
Rectangle {
    id: tile

    property string name
    property string about
    property bool on: false
    // Already there, nothing to choose.
    property bool done: false
    signal toggled

    radius: Theme.radius
    color: on ? Theme.raised : Theme.surface
    border.color: on ? Theme.accent : Theme.line
    border.width: on ? 2 : 1
    opacity: done ? 0.6 : 1
    scale: tap.down ? 0.97 : 1
    Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }
    Behavior on border.color { ColorAnimation { duration: Theme.quick } }
    activeFocusOnTab: !done

    Accessible.role: Accessible.CheckBox
    Accessible.name: name
    Accessible.checked: on || done
    Accessible.onToggleAction: if (!tile.done) tile.toggled()
    Keys.onPressed: event => {
        if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
            event.accepted = true;
            tile.toggled();
        }
    }

    Rectangle {
        id: sign
        anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
        width: 44; height: 44; radius: 10
        color: Theme.tone(tile.name)
        DeckText {
            anchors.centerIn: parent
            text: tile.name.slice(0, 2)
            color: Theme.onTone
            font.family: Theme.display
            font.weight: Font.ExtraBold
            font.pixelSize: 18
        }
    }
    Column {
        anchors { left: sign.right; leftMargin: 12; right: mark.left; rightMargin: 6; verticalCenter: parent.verticalCenter }
        spacing: 2
        DeckText { width: parent.width; text: tile.name; font.pixelSize: 16; font.weight: Font.DemiBold }
        DeckText { width: parent.width; text: tile.done ? qsTr("Already there") : tile.about; color: Theme.quiet; font.pixelSize: 13 }
    }
    Rectangle {
        id: mark
        anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
        width: 24; height: 24; radius: 12
        color: tile.on || tile.done ? Theme.accent : "transparent"
        border.color: tile.on || tile.done ? Theme.accent : Theme.quiet
        border.width: 2
        Glyph { anchors.centerIn: parent; visible: tile.on || tile.done; name: "check"; size: 17; tone: Theme.accentText }
    }
    Tap {
        id: tap
        enabled: !tile.done
        onHit: {
            tile.forceActiveFocus();
            tile.toggled();
        }
    }
}
