import QtQuick
import PiDeck

// What to do when the power button was pressed.
Item {
    id: menu

    property bool shown: false
    // Leaves without doing anything.
    signal closed
    signal dismissed
    signal chosen(string id)

    readonly property var choices: [
        { id: "off", icon: "power", label: qsTr("Switch off") },
        { id: "restart", icon: "restart", label: qsTr("Restart") },
        { id: "logout", icon: "logout", label: qsTr("Log out") }
    ].concat(Desk.alone && Session.canLock() ? [{ id: "lock", icon: "lock", label: qsTr("Lock") }] : [], Desk.alone ? [{ id: "screen", icon: "screen-off", label: qsTr("Screen off") }] : [])

    function open(): void {
        shown = true;
        opacity = 1;
        tiles.itemAt(0).forceActiveFocus();
    }
    function finish(): void {
        shown = false;
        opacity = 0;
        closed();
    }
    function close(): void {
        if (!shown)
            return;
        finish();
        dismissed();
    }
    function choose(id: string): void {
        finish();
        chosen(id);
    }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.9 }
    MouseArea { anchors.fill: parent; enabled: menu.shown; onClicked: menu.close() }

    Column {
        anchors.centerIn: parent
        spacing: 28
        scale: 0.94 + 0.06 * menu.opacity
        DeckText {
            anchors.horizontalCenter: parent.horizontalCenter
            text: qsTr("What shall the deck do?")
            font.family: Theme.display
            font.weight: Font.ExtraBold
            font.pixelSize: 32
            font.letterSpacing: -0.5
            Accessible.role: Accessible.Heading
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 14
            Repeater {
                id: tiles
                model: menu.choices
                Rectangle {
                    id: tile
                    required property var modelData
                    required property int index
                    width: 168
                    height: 168
                    radius: 14
                    color: index === 0 ? Theme.accent : Theme.raised
                    border.color: Theme.line
                    border.width: index === 0 ? 0 : 1
                    scale: tap.down ? 0.95 : 1
                    Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }
                    activeFocusOnTab: true
                    readonly property int focusMargin: 6
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.label
                    Accessible.onPressAction: menu.choose(modelData.id)
                    Keys.onPressed: event => {
                        if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
                            event.accepted = true;
                            menu.choose(modelData.id);
                        }
                    }
                    MouseArea { anchors.fill: parent; z: -1 }
                    Glyph {
                        anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 34 }
                        size: 60
                        name: tile.modelData.icon
                        tone: tile.index === 0 ? Theme.accentText : Theme.text
                    }
                    DeckText {
                        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 12; bottomMargin: 24 }
                        horizontalAlignment: Text.AlignHCenter
                        text: tile.modelData.label
                        color: tile.index === 0 ? Theme.accentText : Theme.text
                        font.weight: Font.DemiBold
                    }
                    Tap { id: tap; onHit: menu.choose(tile.modelData.id) }
                }
            }
        }
        DeckText {
            anchors.horizontalCenter: parent.horizontalCenter
            text: qsTr("Open programs are closed. Pressing the button again switches off.")
            color: Theme.quiet
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 12
            DeckButton {
                height: 52
                icon: "timer"
                text: Timers.offAt > 0 ? qsTr("Off at %1").arg(Qt.formatTime(new Date(Timers.offAt), "hh:mm")) : qsTr("Switch off later …")
                onClicked: menu.choose("later")
                MouseArea { anchors.fill: parent; z: -1 }
            }
            DeckButton {
                height: 52
                text: qsTr("Cancel")
                onClicked: menu.close()
                MouseArea { anchors.fill: parent; z: -1 }
            }
        }
    }
}
