import QtQuick
import PiDeck

Rectangle {
    id: tile

    property var program: ({})
    property bool selected: false
    property int iconSize: 64
    signal activated

    // A calm colour of its own for every program.
    readonly property var tones: ["#35505F", "#6B4030", "#4A5238", "#5B3B45", "#3B4660", "#665230"]
    function tone(name: string): string {
        let sum = 7;
        for (let i = 0; i < name.length; ++i)
            sum = (sum * 33 + name.charCodeAt(i)) % 65521;
        return tones[sum % tones.length];
    }

    radius: Theme.radius
    color: tone(program.name ?? "")
    border.color: selected ? Theme.text : "transparent"
    border.width: 3
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: program.name ?? ""
    Accessible.onPressAction: tile.activated()

    Keys.onPressed: event => {
        if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
            event.accepted = true;
            tile.activated();
        }
    }

    Image {
        id: picture
        anchors { horizontalCenter: parent.horizontalCenter; verticalCenter: parent.verticalCenter; verticalCenterOffset: -14 }
        width: tile.iconSize
        height: tile.iconSize
        source: tile.program.icon ?? ""
        sourceSize: Qt.size(tile.iconSize * 2, tile.iconSize * 2)
        fillMode: Image.PreserveAspectFit
        asynchronous: true
        visible: status === Image.Ready
    }
    DeckText {
        anchors.centerIn: picture
        visible: !picture.visible && picture.status !== Image.Loading
        text: (tile.program.name ?? "").slice(0, 2)
        font.family: Theme.display
        font.weight: Font.ExtraBold
        font.pixelSize: tile.iconSize * 0.7
    }
    DeckText {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 10 }
        horizontalAlignment: Text.AlignHCenter
        text: tile.program.name ?? ""
        font.pixelSize: 15
        font.weight: Font.DemiBold
    }
    TapHandler {
        onTapped: {
            tile.forceActiveFocus();
            tile.activated();
        }
    }
    FocusRing { anchors.margins: -5; border.color: Theme.accent }
}
