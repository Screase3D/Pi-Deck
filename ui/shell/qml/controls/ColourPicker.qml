import QtQuick
import PiDeck

// The colour of everything that stands out, as spots to touch.
Row {
    id: picker

    property int size: 54
    spacing: 8
    function focusCurrent(): void { spots.itemAt(Math.max(0, Theme.accents.findIndex(a => a.value === Prefs.accent)))?.forceActiveFocus(); }

    Repeater {
        id: spots
        model: Theme.accents
        Rectangle {
            id: spot
            required property var modelData
            readonly property bool here: Prefs.accent === modelData.value
            width: (picker.width - picker.spacing * (Theme.accents.length - 1)) / Theme.accents.length
            height: picker.size
            radius: Theme.buttonRadius
            color: modelData.color
            border.color: here ? Theme.text : "transparent"
            border.width: 3
            activeFocusOnTab: true
            scale: tap.down ? 0.92 : 1
            Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }
            Accessible.role: Accessible.RadioButton
            Accessible.name: modelData.label
            Accessible.checked: here
            Accessible.onPressAction: Prefs.accent = modelData.value
            Keys.onPressed: event => {
                if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
                    event.accepted = true;
                    Prefs.accent = modelData.value;
                }
            }
            Glyph { anchors.centerIn: parent; visible: spot.here; name: "check"; size: 24; tone: Theme.accentText }
            Tap {
                id: tap
                onHit: {
                    spot.forceActiveFocus();
                    Prefs.accent = spot.modelData.value;
                }
            }
        }
    }
}
