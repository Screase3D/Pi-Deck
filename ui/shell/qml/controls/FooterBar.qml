import QtQuick
import PiDeck

Rectangle {
    id: footer

    // List of `key` and `label`.
    property var hints: []
    property string note
    signal menuRequested

    height: 44
    color: Theme.ground
    Rectangle { width: parent.width; height: 1; color: Theme.line }

    Row {
        anchors { left: parent.left; leftMargin: Theme.margin; verticalCenter: parent.verticalCenter }
        spacing: 20
        Repeater {
            model: footer.hints
            KeyHint {
                required property var modelData
                key: modelData.key
                label: modelData.label
            }
        }
    }
    Row {
        anchors { right: parent.right; rightMargin: Theme.margin - 10; top: parent.top; bottom: parent.bottom }
        spacing: 10
        DeckText {
            anchors.verticalCenter: parent.verticalCenter
            text: footer.note
            color: Theme.quiet
            font.pixelSize: 14
        }
        Item {
            id: menu
            width: menuLabel.implicitWidth + 20
            height: parent.height
            activeFocusOnTab: true
            readonly property int focusMargin: -4
            readonly property int radius: 2
            Accessible.role: Accessible.Button
            Accessible.name: menuLabel.text
            Keys.onReturnPressed: footer.menuRequested()
            Keys.onEnterPressed: footer.menuRequested()
            DeckText {
                id: menuLabel
                anchors.centerIn: parent
                text: qsTr("Quick menu")
                font.pixelSize: 14
                font.weight: Font.DemiBold
            }
            TapHandler { onTapped: footer.menuRequested() }
        }
    }
}
