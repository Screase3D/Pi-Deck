import QtQuick
import PiDeck

Rectangle {
    id: button

    property string text
    property bool primary: false
    property bool danger: false
    // Marks the chosen one of a group.
    property bool selected: false
    property int fontSize: 15
    property int padding: 20
    readonly property bool filled: primary || selected
    signal clicked

    implicitWidth: label.implicitWidth + 2 * padding
    implicitHeight: Theme.touch
    radius: Theme.buttonRadius
    color: filled ? Theme.accent : Theme.raised
    border.color: danger ? Theme.error : Theme.line
    border.width: filled ? 0 : 1
    opacity: enabled ? 1 : 0.45
    activeFocusOnTab: true
    scale: tap.pressed ? 0.96 : 1

    Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }
    Behavior on color { ColorAnimation { duration: Theme.quick } }
    Behavior on opacity { NumberAnimation { duration: Theme.normal } }

    Accessible.role: Accessible.Button
    Accessible.name: text
    Accessible.checked: selected
    Accessible.onPressAction: button.clicked()

    Keys.onPressed: event => {
        if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key)) {
            event.accepted = true;
            if (!event.isAutoRepeat)
                button.clicked();
        }
    }

    DeckText {
        id: label
        anchors.centerIn: parent
        width: Math.min(implicitWidth, parent.width - 12)
        horizontalAlignment: Text.AlignHCenter
        text: button.text
        color: button.filled ? Theme.accentText : button.danger ? Theme.errorText : Theme.text
        font.family: button.primary ? Theme.display : Theme.body
        font.weight: button.primary ? Font.Bold : Font.DemiBold
        font.pixelSize: button.fontSize
    }
    TapHandler {
        id: tap
        onTapped: {
            button.forceActiveFocus();
            button.clicked();
        }
    }
}
