import QtQuick
import PiDeck

// Something to tick off in a long list, with an icon and what it takes.
Rectangle {
    id: row

    property string label
    // Smaller second line.
    property string detail
    property string value
    // Where the picture is, and a symbol for those without.
    property url picture
    property string symbol: "tools"
    property bool on: false
    signal toggled

    implicitHeight: 62
    radius: Theme.buttonRadius
    color: Theme.raised
    border.color: on ? Theme.accent : Theme.line
    opacity: enabled ? 1 : 0.45
    scale: tap.down ? 0.985 : 1
    Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }
    Behavior on border.color { ColorAnimation { duration: Theme.quick } }
    activeFocusOnTab: true

    Accessible.role: Accessible.CheckBox
    Accessible.name: label
    Accessible.checked: on
    Accessible.onToggleAction: row.toggled()

    Keys.onPressed: event => {
        if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
            event.accepted = true;
            row.toggled();
        }
    }
    Rectangle {
        id: box
        anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter }
        width: 24; height: 24; radius: 6
        color: row.on ? Theme.accent : "transparent"
        border.color: row.on ? Theme.accent : Theme.quiet
        border.width: 2
        Glyph { anchors.centerIn: parent; visible: row.on; name: "check"; size: 18; tone: Theme.accentText }
    }
    Item {
        id: sign
        anchors { left: box.right; leftMargin: 14; verticalCenter: parent.verticalCenter }
        width: 34; height: 34
        Image {
            id: image
            anchors.fill: parent
            source: row.picture
            sourceSize: Qt.size(68, 68)
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            visible: status === Image.Ready
        }
        Glyph { anchors.centerIn: parent; visible: !image.visible && image.status !== Image.Loading; name: row.symbol; size: 26; tone: Theme.quiet }
    }
    Column {
        anchors { left: sign.right; leftMargin: 12; right: size.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
        spacing: 2
        DeckText {
            width: parent.width
            text: row.label
            font.pixelSize: 15
            font.weight: Font.Medium
        }
        DeckText {
            width: parent.width
            visible: text !== ""
            text: row.detail
            color: Theme.quiet
            font.pixelSize: 13
        }
    }
    DeckText {
        id: size
        anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
        text: row.value
        color: Theme.quiet
        font.family: Theme.display
        font.pixelSize: 15
    }
    Tap {
        id: tap
        onHit: {
            row.forceActiveFocus();
            row.toggled();
        }
    }
}
