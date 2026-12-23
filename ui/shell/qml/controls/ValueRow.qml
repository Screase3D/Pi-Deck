import QtQuick
import PiDeck

Item {
    id: row
    property string label
    property string value
    property color tone: Theme.text

    implicitHeight: 34

    DeckText {
        id: name
        anchors { left: parent.left; verticalCenter: parent.verticalCenter }
        text: row.label
        color: Theme.quiet
    }
    DeckText {
        anchors { left: name.right; leftMargin: 10; right: parent.right; verticalCenter: parent.verticalCenter }
        horizontalAlignment: Text.AlignRight
        text: row.value
        color: row.tone
        font.weight: Font.DemiBold
    }
}
