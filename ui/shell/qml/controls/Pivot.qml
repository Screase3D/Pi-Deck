import QtQuick
import PiDeck

// The pages of one area, the open one is bright.
Row {
    id: pivot
    property var pages: []
    property string current
    signal opened(string id)

    height: Theme.touch
    spacing: 22

    Repeater {
        model: pivot.pages
        Item {
            id: entry
            required property var modelData
            readonly property bool active: modelData.id === pivot.current
            width: label.implicitWidth
            height: pivot.height
            activeFocusOnTab: true
            Accessible.role: Accessible.PageTab
            Accessible.name: modelData.label
            Accessible.selected: active
            Keys.onReturnPressed: pivot.opened(modelData.id)
            Keys.onEnterPressed: pivot.opened(modelData.id)

            Heading {
                id: label
                anchors.verticalCenter: parent.verticalCenter
                text: entry.modelData.label
                color: entry.active ? Theme.text : Theme.quiet
                font.pixelSize: 22
            }
            TapHandler { margin: 10; onTapped: pivot.opened(entry.modelData.id) }
            FocusRing { anchors { margins: 2; leftMargin: -7; rightMargin: -7 } radius: 8 }
        }
    }
}
