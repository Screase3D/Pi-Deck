import QtQuick
import PiDeck

Rectangle {
    id: row

    property string label
    // Smaller second line.
    property string detail
    property bool on: false
    signal toggled

    implicitHeight: detail ? 62 : Theme.touch
    radius: Theme.buttonRadius
    color: Theme.raised
    border.color: Theme.line
    opacity: enabled ? 1 : 0.45
    scale: tap.pressed ? 0.985 : 1
    Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }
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
    Column {
        anchors { left: parent.left; leftMargin: 14; right: state.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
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
        id: state
        anchors { right: toggle.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
        text: row.on ? qsTr("On") : qsTr("Off")
        color: row.on ? Theme.accent : Theme.quiet
        font.pixelSize: 15
        font.weight: Font.DemiBold
    }
    Item {
        id: toggle
        anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
        width: 40
        height: 22
        Rectangle {
            anchors.fill: parent
            radius: 11
            color: row.on ? Theme.accent : Theme.empty
            Behavior on color { ColorAnimation { duration: Theme.normal } }
        }
        Rectangle {
            x: row.on ? parent.width - width - 3 : 3
            anchors.verticalCenter: parent.verticalCenter
            width: 16; height: 16; radius: 8
            color: row.on ? Theme.accentText : Theme.quiet
            Behavior on x { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutBack } }
        }
    }
    TapHandler {
        id: tap
        onTapped: {
            row.forceActiveFocus();
            row.toggled();
        }
    }
}
