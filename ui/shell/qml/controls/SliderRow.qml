import QtQuick
import PiDeck

Item {
    id: row

    property string label
    // Takes the place of the label.
    property string icon
    property string text
    property real value: 0
    property real from: 0
    property real step: 0.05
    // Width of the label.
    property int room: 96
    signal moved(real value)

    implicitHeight: 44
    opacity: enabled ? 1 : 0.45

    DeckText {
        id: name
        width: row.icon ? 34 : row.room
        anchors.verticalCenter: parent.verticalCenter
        text: row.icon ? "" : row.label
        color: Theme.quiet
        font.pixelSize: 15
    }
    Glyph { anchors.verticalCenter: parent.verticalCenter; visible: row.icon !== ""; name: row.icon; tone: Theme.quiet; size: 22 }
    DeckSlider {
        anchors { left: name.right; right: number.left; rightMargin: 4; verticalCenter: parent.verticalCenter }
        height: row.height
        from: row.from
        to: 1
        step: row.step
        value: row.value
        Accessible.name: row.label
        onMoved: value => row.moved(value)
    }
    DeckText {
        id: number
        anchors { right: parent.right; verticalCenter: parent.verticalCenter }
        width: 46
        horizontalAlignment: Text.AlignRight
        text: row.text
        font.pixelSize: 15
        font.weight: Font.DemiBold
    }
}
