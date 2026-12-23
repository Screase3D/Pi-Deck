import QtQuick
import PiDeck

// Something that plays or records, with its volume.
Rectangle {
    id: row

    property string icon: "sound"
    property string label
    // Only one of the devices is the usual one, programs have no such mark.
    property bool choosable: true
    property bool chosen: false
    property bool muted: false
    property real volume: 0
    signal picked
    signal muteToggled
    signal volumeMoved(real value)

    implicitHeight: 76
    radius: Theme.buttonRadius
    color: Theme.surface
    border.color: chosen ? Theme.accent : Theme.line
    Behavior on border.color { ColorAnimation { duration: Theme.quick } }

    Item {
        id: head
        anchors { left: parent.left; right: parent.right; top: parent.top }
        height: 38
        activeFocusOnTab: row.choosable
        Accessible.role: Accessible.RadioButton
        Accessible.name: row.label
        Accessible.checked: row.chosen
        Accessible.onPressAction: row.picked()
        Keys.onPressed: event => {
            if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
                event.accepted = true;
                row.picked();
            }
        }
        DeckText {
            anchors { left: parent.left; leftMargin: 14; right: state.left; rightMargin: 10; verticalCenter: parent.verticalCenter; verticalCenterOffset: 3 }
            text: row.label
            font.pixelSize: 15
            font.weight: Font.DemiBold
        }
        DeckText {
            id: state
            anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter; verticalCenterOffset: 3 }
            visible: row.choosable
            text: row.chosen ? qsTr("In use") : qsTr("Use this")
            color: row.chosen ? Theme.accent : Theme.quiet
            font.pixelSize: 14
            font.weight: Font.DemiBold
        }
        Tap {
            enabled: row.choosable
            onHit: {
                head.forceActiveFocus();
                row.picked();
            }
        }
    }
    DeckButton {
        id: mute
        anchors { left: parent.left; leftMargin: 6; bottom: parent.bottom }
        width: 40; height: 40
        padding: 0
        icon: row.muted ? "sound-off" : row.icon
        color: "transparent"
        border.width: 0
        Accessible.name: qsTr("Mute %1").arg(row.label)
        Accessible.role: Accessible.CheckBox
        Accessible.checked: row.muted
        onClicked: row.muteToggled()
    }
    DeckSlider {
        anchors { left: mute.right; leftMargin: 2; right: number.left; verticalCenter: mute.verticalCenter }
        height: 40
        from: 0
        to: 1
        step: 0.05
        value: row.volume
        opacity: row.muted ? 0.45 : 1
        Accessible.name: row.label
        onMoved: value => row.volumeMoved(value)
    }
    DeckText {
        id: number
        anchors { right: parent.right; rightMargin: 14; verticalCenter: mute.verticalCenter }
        width: 52
        horizontalAlignment: Text.AlignRight
        text: Fmt.percent(row.volume * 100)
        font.pixelSize: 15
        font.weight: Font.DemiBold
    }
}
