import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal openRequested(string id)
    readonly property var hints: [
        { key: "Enter", label: qsTr("Start") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: qsTr("%n program(s)", "", Programs.list.length)

    Heading {
        x: Theme.margin; y: 10
        height: Theme.touch
        verticalAlignment: Text.AlignVCenter
        text: qsTr("Installed programs")
        font.pixelSize: 22
    }
    GridView {
        id: grid
        // The margins leave room for the focus ring, which is clipped too.
        anchors { fill: parent; topMargin: 60; leftMargin: Theme.margin - 8; rightMargin: Theme.margin - 12 }
        topMargin: 8
        leftMargin: 8
        bottomMargin: 12
        clip: true
        readonly property int columns: Math.max(4, Math.floor((width - 8) / 165))
        cellWidth: Math.floor((width - 8) / columns)
        cellHeight: 148
        keyNavigationEnabled: false
        cacheBuffer: 4000
        model: Programs.list
        delegate: Item {
            required property var modelData
            width: grid.cellWidth
            height: grid.cellHeight
            AppTile {
                anchors { fill: parent; rightMargin: 12; bottomMargin: 12 }
                program: parent.modelData
                onActivated: {
                    Prefs.lastProgram = program.id;
                    Programs.start(program.id);
                }
            }
        }
    }
    DeckText {
        anchors.centerIn: parent
        visible: Programs.list.length === 0
        text: qsTr("No programs found.")
        color: Theme.quiet
    }
}
