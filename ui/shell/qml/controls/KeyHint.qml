import QtQuick
import PiDeck

Row {
    property alias key: cap.text
    property alias label: text.text
    spacing: 7

    Rectangle {
        anchors.verticalCenter: parent.verticalCenter
        width: cap.implicitWidth + 16
        height: 23
        radius: 5
        color: "transparent"
        border.color: Theme.line
        DeckText {
            id: cap
            anchors.centerIn: parent
            font.family: Theme.display
            font.weight: Font.Medium
            font.pixelSize: 13
        }
    }
    DeckText {
        id: text
        anchors.verticalCenter: parent.verticalCenter
        color: Theme.quiet
        font.pixelSize: 14
    }
}
