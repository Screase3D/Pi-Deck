import QtQuick
import PiDeck

// A setting with a few choices.
Rectangle {
    id: row

    property string label
    property string detail
    property alias options: choices.options
    property alias current: choices.current
    property alias buttonHeight: choices.buttonHeight
    property alias padding: choices.padding
    signal picked(var value)

    implicitHeight: 62
    opacity: enabled ? 1 : 0.45
    radius: Theme.buttonRadius
    color: Theme.surface
    border.color: Theme.line

    Column {
        anchors { left: parent.left; leftMargin: 14; right: choices.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
        spacing: 2
        DeckText {
            width: parent.width
            text: row.label
            font.pixelSize: 15
            font.weight: Font.Medium
        }
        DeckText {
            width: parent.width
            visible: text !== ""
            text: row.detail
            color: Theme.quiet
            font.pixelSize: 13
        }
    }
    Segmented {
        id: choices
        anchors { right: parent.right; rightMargin: 7; verticalCenter: parent.verticalCenter }
        padding: 14
        onPicked: value => row.picked(value)
    }
}
