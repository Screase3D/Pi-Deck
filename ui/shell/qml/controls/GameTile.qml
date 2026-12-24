import QtQuick
import PiDeck

// A game with its picture, or with its first letters.
Item {
    id: tile

    property var game: ({})
    property bool selected: false
    signal chosen
    signal started
    signal held

    readonly property int focusMargin: 0
    readonly property int radius: Theme.radius
    readonly property Item focusTarget: picture
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: (game.title ?? "") + ", " + (game.consoleName ?? "")
    Accessible.onPressAction: tile.started()
    onActiveFocusChanged: if (activeFocus) chosen()
    Keys.onPressed: event => {
        if (event.isAutoRepeat)
            return;
        if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key))
            tile.started();
        else if (event.key === Qt.Key_F)
            tile.held();
        else
            return;
        event.accepted = true;
    }

    Rectangle {
        id: picture
        opacity: tile.game.away && tile.game.remote ? 0.5 : 1
        width: parent.width
        height: parent.height - 50
        radius: Theme.radius
        // Always the same colour for the same console.
        readonly property var tones: ["#35505f", "#5e3b43", "#3b4563", "#4d5532", "#5e4a32", "#4f3b5e", "#2f5750"]
        color: tones[[...String(tile.game.console ?? "")].reduce((sum, c) => sum + c.charCodeAt(0), 0) % tones.length]
        scale: tap.down ? 0.97 : 1
        Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }
        clip: true
        Image {
            id: cover
            anchors.fill: parent
            source: tile.game.cover ?? ""
            sourceSize: Qt.size(width * 2, 0)
            // A tall box is shown as a whole, the small pictures of PSP games
            // fill the tile.
            fillMode: implicitHeight > implicitWidth * 1.2 ? Image.PreserveAspectFit : Image.PreserveAspectCrop
            asynchronous: true
            smooth: true
            opacity: status === Image.Ready ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Theme.normal } }
        }
        DeckText {
            anchors.centerIn: parent
            visible: cover.status !== Image.Ready
            text: String(tile.game.title ?? "").split(" ").map(w => w[0]).join("").slice(0, 3)
            color: Theme.onTone
            font.family: Theme.display
            font.weight: Font.ExtraBold
            font.pixelSize: 38
        }
        // On a NAS.
        Rectangle {
            anchors { left: parent.left; bottom: parent.bottom; margins: 7 }
            visible: tile.game.remote ?? false
            width: 28; height: 28; radius: 6
            color: Theme.ground
            opacity: 0.86
            Glyph { anchors.centerIn: parent; name: "server"; size: 17; tone: tile.game.away ? Theme.quiet : Theme.text }
        }
        Glyph {
            anchors { right: parent.right; top: parent.top; margins: 8 }
            visible: tile.game.favourite ?? false
            name: "star"
            tone: Theme.night.accent
            size: 22
        }
        Rectangle {
            anchors.fill: parent
            radius: Theme.radius
            color: "transparent"
            border { width: 3; color: Theme.text }
            visible: tile.selected
        }
    }
    DeckText { id: title; anchors { left: parent.left; right: parent.right; top: picture.bottom; topMargin: 7 } text: tile.game.title ?? ""; font.pixelSize: 15; font.weight: Font.DemiBold }
    DeckText { anchors { left: parent.left; right: parent.right; top: title.bottom; topMargin: 1 } text: tile.game.consoleName ?? ""; color: Theme.quiet; font.pixelSize: 14 }
    Tap {
        id: tap
        onHit: {
            // The first touch shows it, the second one starts.
            const again = tile.selected;
            tile.forceActiveFocus();
            tile.chosen();
            if (again)
                tile.started();
        }
        onLongPressed: if (reached) tile.held()
    }
}
