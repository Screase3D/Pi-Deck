import QtQuick
import PiDeck

// Readings of the last ten minutes with three labelled lines.
Item {
    id: graph

    property var values: []
    property real from: 0
    property real to: 100
    property color color: Theme.accent
    // Turns a level into its label.
    property var label: value => Fmt.number(value, 0)
    property int labelWidth: 44

    Repeater {
        model: [graph.to, (graph.to + graph.from) / 2, graph.from]
        Item {
            required property real modelData
            required property int index
            y: 8 + index * (graph.height - 16) / 2
            width: graph.width
            Rectangle {
                anchors { left: parent.left; leftMargin: graph.labelWidth; right: parent.right }
                height: 1
                color: Theme.empty
            }
            DeckText {
                anchors.verticalCenter: parent.top
                width: graph.labelWidth - 8
                horizontalAlignment: Text.AlignRight
                text: graph.label(parent.modelData)
                color: Theme.quiet
                font.pixelSize: 13
            }
        }
    }
    LineShape {
        anchors { fill: parent; leftMargin: graph.labelWidth; topMargin: 8; bottomMargin: 8 }
        textureSize: Qt.size(Math.ceil(width * Theme.scale), Math.ceil(height * Theme.scale))
        color: graph.color
        fill: 0.18
        points: {
            const list = graph.values.filter(v => v !== undefined && v !== null);
            if (list.length < 2 || width <= 0)
                return [];
            return list.map((v, i) => Qt.point(i / (list.length - 1) * width,
                Math.max(1.5, Math.min(height, height - (v - graph.from) / (graph.to - graph.from) * height))));
        }
    }
    DeckText {
        anchors.centerIn: parent
        visible: graph.values.length < 2 && Daemon.connected
        text: qsTr("Collecting readings …")
        color: Theme.quiet
    }
}
