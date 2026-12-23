import QtQuick
import PiDeck

// Shows which control has the focus once the keyboard is used.
Rectangle {
    anchors.fill: parent
    anchors.margins: -4
    radius: (parent.radius ?? 0) + 4
    color: "transparent"
    border.width: 3
    border.color: Theme.text
    visible: parent.activeFocus && Navigator.keyboard
    z: 10
}
