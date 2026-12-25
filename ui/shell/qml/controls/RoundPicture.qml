import QtQuick
import PiDeck

// A picture with round corners. Nothing cuts them off, a frame in the colour
// of the ground lies on top. It needs `frame` pixels around the picture.
Item {
    id: round

    property alias source: picture.source
    property alias sourceSize: picture.sourceSize
    property alias fillMode: picture.fillMode
    property alias verticalAlignment: picture.verticalAlignment
    property alias cache: picture.cache
    readonly property bool ready: picture.status === Image.Ready
    property int radius: 6
    property color ground: Theme.surface
    readonly property int frame: 4

    Image {
        id: picture
        anchors.fill: parent
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        autoTransform: true
        opacity: status === Image.Ready ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.normal } }
    }
    Rectangle {
        anchors { fill: parent; margins: -round.frame }
        visible: round.ready
        radius: round.radius + round.frame
        color: "transparent"
        border { width: round.frame; color: round.ground }
    }
}
