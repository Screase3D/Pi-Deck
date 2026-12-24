import QtQuick
import PiDeck

// A touch button the way the helper draws it, see pad.rs.
Item {
    id: part

    property string kind
    property bool shapes: false
    property color ink: Theme.night.text
    readonly property color ground: Qt.rgba(20 / 255, 20 / 255, 19 / 255, 0.5)
    // Everything below is drawn for the usual size.
    readonly property real k: width / PadLayouts.extent(kind).width

    component Round: Rectangle {
        property string letter
        property string shape
        width: 66 * part.k; height: width; radius: width / 2
        color: part.ground
        border { width: 2; color: part.ink }
        DeckText { anchors.centerIn: parent; visible: !part.shapes || part.kind === "pair"; text: parent.letter; color: part.ink; font.family: Theme.display; font.weight: Font.Bold; font.pixelSize: Math.max(6, 26 * part.k) }
        DeckText { anchors.centerIn: parent; visible: part.shapes && part.kind !== "pair"; text: parent.shape; color: part.ink; font.pixelSize: Math.max(6, 30 * part.k) }
    }
    Repeater {
        model: part.kind === "cross" ? [["raise", 1, 0], ["back", 0, 1], ["forward", 2, 1], ["lower", 1, 2]] : []
        Rectangle {
            required property var modelData
            readonly property real arm: part.width / 3
            x: modelData[1] * arm + 1; y: modelData[2] * arm + 1
            width: arm - 2; height: arm - 2
            radius: 10 * part.k
            color: part.ground
            border { width: 2; color: part.ink }
            Glyph { anchors.centerIn: parent; name: parent.modelData[0]; tone: part.ink; size: Math.max(8, 30 * part.k) }
        }
    }
    Rectangle {
        anchors.fill: parent
        visible: part.kind.endsWith("stick")
        radius: width / 2
        color: part.ground
        border { width: 2; color: part.ink }
        Rectangle { anchors.centerIn: parent; width: parent.width * 0.42; height: width; radius: width / 2; color: Qt.alpha(part.ink, 0.6) }
    }
    Repeater {
        model: part.kind === "buttons" ? [["A", "✕", 0.5, 0.82], ["B", "○", 0.82, 0.5], ["X", "□", 0.18, 0.5], ["Y", "△", 0.5, 0.18]] : part.kind === "pair" ? [["A", "", 0.76, 0.32], ["B", "", 0.24, 0.68]] : []
        Round {
            required property var modelData
            letter: modelData[0]
            shape: modelData[1]
            x: modelData[2] * part.width - width / 2
            y: modelData[3] * part.height - height / 2
        }
    }
    Rectangle {
        anchors.fill: parent
        visible: ["l", "r", "l2", "r2", "select", "start"].includes(part.kind)
        radius: 14 * part.k
        color: part.ground
        border { width: 2; color: part.ink }
        DeckText { anchors.centerIn: parent; text: PadLayouts.names[part.kind] ?? ""; color: part.ink; font.weight: Font.DemiBold; font.pixelSize: Math.max(6, (parent.height > 50 * part.k ? 21 : 17) * part.k) }
    }
}
