import QtQuick
import PiDeck

// A number to turn with the finger, the wheel or the arrow keys.
Rectangle {
    id: dial

    property int count: 60
    property int value: 0
    // Numbers in between are left out.
    property int step: 1
    property string label
    signal turned

    function show(number: int): void {
        value = number;
        list.positionViewAtIndex(Math.round(number / step), ListView.Center);
        list.currentIndex = Math.round(number / step);
    }

    implicitWidth: 110
    implicitHeight: 168
    radius: Theme.radius
    color: Theme.surface
    border.color: activeFocus ? Theme.accent : Theme.line
    activeFocusOnTab: true
    clip: true
    Accessible.role: Accessible.SpinBox
    Accessible.name: label + " " + value
    Keys.onPressed: event => {
        if (event.key === Qt.Key_Up)
            list.currentIndex = (list.currentIndex + list.count - 1) % list.count;
        else if (event.key === Qt.Key_Down)
            list.currentIndex = (list.currentIndex + 1) % list.count;
        else
            return;
        event.accepted = true;
    }
    Rectangle {
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 6 }
        height: 56
        radius: 8
        color: Theme.raised
    }
    ListView {
        id: list
        anchors { fill: parent; margins: 1 }
        model: Math.ceil(dial.count / dial.step)
        snapMode: ListView.SnapToItem
        highlightRangeMode: ListView.StrictlyEnforceRange
        preferredHighlightBegin: height / 2 - 28
        preferredHighlightEnd: height / 2 + 28
        highlightMoveDuration: Theme.normal
        keyNavigationEnabled: false
        onCurrentIndexChanged: {
            if (dial.value !== currentIndex * dial.step) {
                dial.value = currentIndex * dial.step;
                dial.turned();
            }
        }
        delegate: Item {
            required property int index
            readonly property bool chosen: ListView.isCurrentItem
            width: list.width
            height: 56
            DeckText {
                anchors.centerIn: parent
                text: String(parent.index * dial.step).padStart(2, "0")
                font.family: Theme.display
                font.weight: Font.Bold
                font.pixelSize: parent.chosen ? 38 : 24
                opacity: parent.chosen ? 1 : 0.35
                Behavior on font.pixelSize { NumberAnimation { duration: Theme.quick } }
            }
            Tap { onHit: list.currentIndex = parent.index }
        }
    }
}
