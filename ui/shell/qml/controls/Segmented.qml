import QtQuick
import PiDeck

// A few choices next to each other. `options` holds `value` and `label`.
Row {
    id: group

    property var options: []
    property var current
    property int buttonHeight: Theme.touch
    property int padding: 20
    // Share the width evenly instead of following the text.
    property bool stretch: false
    signal picked(var value)

    function focusCurrent(): void {
        const at = Math.max(0, options.findIndex(o => o.value === current));
        buttons.itemAt(at)?.forceActiveFocus();
    }

    spacing: Theme.buttonGap

    Repeater {
        id: buttons
        model: group.options
        DeckButton {
            required property var modelData
            text: modelData.label
            selected: modelData.value === group.current
            padding: group.padding
            implicitHeight: group.buttonHeight
            width: group.stretch ? (group.width - group.spacing * (group.options.length - 1)) / group.options.length
                                 : implicitWidth
            Accessible.role: Accessible.RadioButton
            onClicked: group.picked(modelData.value)
        }
    }
}
