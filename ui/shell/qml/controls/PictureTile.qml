import QtQuick
import PiDeck

// A small picture to choose, with its name below.
Item {
    id: tile

    property url source
    property string label
    // Shown instead of a picture.
    property string sign
    property bool selected: false
    signal chosen

    activeFocusOnTab: true
    readonly property Item focusTarget: frame
    scale: tap.down ? 0.97 : 1
    Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }
    Accessible.role: Accessible.RadioButton
    Accessible.name: label
    Accessible.checked: selected
    Accessible.onPressAction: tile.chosen()
    Keys.onPressed: event => {
        if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
            event.accepted = true;
            tile.chosen();
        }
    }

    Rectangle {
        id: frame
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: name.top; bottomMargin: 6 }
        radius: 6
        color: Theme.raised
        border.color: tile.selected ? Theme.accent : Theme.line
        border.width: tile.selected ? 3 : 1
        Image {
            anchors { fill: parent; margins: tile.selected ? 5 : 2 }
            source: tile.source
            sourceSize.width: 320
            fillMode: Image.PreserveAspectCrop
            autoTransform: true
            asynchronous: true
        }
        DeckText {
            anchors.centerIn: parent
            visible: tile.sign !== ""
            text: tile.sign
            color: Theme.accent
            font.family: Theme.display
            font.weight: Font.ExtraBold
            font.pixelSize: 30
        }
    }
    DeckText {
        id: name
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        horizontalAlignment: Text.AlignHCenter
        text: tile.label
        color: tile.selected ? Theme.text : Theme.quiet
        font.pixelSize: 14
        font.weight: tile.selected ? Font.DemiBold : Font.Normal
    }
    Tap {
        id: tap
        onHit: {
            tile.forceActiveFocus();
            tile.chosen();
        }
    }
}
