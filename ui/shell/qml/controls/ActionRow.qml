import QtQuick
import PiDeck

// A setting with its value and a button to change it.
Rectangle {
    id: row

    property string label
    property string detail
    property string value
    property alias action: button.text
    signal requested

    implicitHeight: 62
    opacity: enabled ? 1 : 0.45
    radius: Theme.buttonRadius
    color: Theme.surface
    border.color: Theme.line

    Column {
        anchors { left: parent.left; leftMargin: 14; right: shownValue.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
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
    DeckText {
        id: shownValue
        anchors { right: button.left; rightMargin: 14; verticalCenter: parent.verticalCenter }
        width: Math.min(implicitWidth, 300)
        text: row.value
        font.weight: Font.DemiBold
    }
    DeckButton {
        id: button
        anchors { right: parent.right; rightMargin: 7; verticalCenter: parent.verticalCenter }
        text: qsTr("Change")
        onClicked: row.requested()
    }
}
