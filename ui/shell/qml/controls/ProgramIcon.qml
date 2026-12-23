import QtQuick
import PiDeck

// Icon of a program or its first letters.
Item {
    id: item

    property var program: ({})
    property string name: program.name ?? ""

    Image {
        id: picture
        anchors.fill: parent
        source: item.program.icon ?? ""
        sourceSize: Qt.size(width * 2, height * 2)
        fillMode: Image.PreserveAspectFit
        asynchronous: true
        visible: status === Image.Ready
    }
    DeckText {
        anchors.centerIn: parent
        visible: !picture.visible && picture.status !== Image.Loading
        text: item.name.slice(0, 2)
        font.family: Theme.display
        font.weight: Font.ExtraBold
        font.pixelSize: item.height * 0.7
    }
}
