import QtQuick
import PiDeck

Rectangle {
    id: row

    property string label
    property bool on: false
    signal toggled

    implicitHeight: Theme.touch
    radius: Theme.buttonRadius
    color: Theme.raised
    border.color: Theme.line
    opacity: enabled ? 1 : 0.45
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
    DeckText {
        anchors { left: parent.left; leftMargin: 14; right: state.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
        text: row.label
        font.pixelSize: 15
        font.weight: Font.Medium
    }
    DeckText {
        id: state
        anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
        text: row.on ? qsTr("On") : qsTr("Off")
        color: row.on ? Theme.accent : Theme.quiet
        font.pixelSize: 15
        font.weight: Font.DemiBold
    }
    TapHandler {
        onTapped: {
            row.forceActiveFocus();
            row.toggled();
        }
    }
    FocusRing {}
}
