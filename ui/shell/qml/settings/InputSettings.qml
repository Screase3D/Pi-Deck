import QtQuick
import PiDeck

Column {
    id: input

    required property var owner
    readonly property var layout: Layouts.all.find(l => l.id === Prefs.keyLayout)
    readonly property var variants: layout?.variants ?? []

    spacing: 8
    Component.onCompleted: Layouts.load()

    Heading { text: qsTr("Keyboard"); height: 30 }
    ActionRow {
        width: parent.width
        label: qsTr("Layout")
        detail: qsTr("Also for the keyboard on the screen")
        value: Prefs.keyLayout === "" ? qsTr("Like the system") : input.layout?.name ?? Prefs.keyLayout
        onRequested: {
            const own = qsTr("Like the system");
            input.owner.pickRequested(qsTr("Layout"), [own].concat(Layouts.all.map(l => l.name)), value, name => {
                Prefs.keyVariant = "";
                Prefs.keyLayout = name === own ? "" : Layouts.all.find(l => l.name === name).id;
            });
        }
    }
    ActionRow {
        width: parent.width
        visible: input.variants.length > 0
        label: qsTr("Variant")
        value: input.variants.find(v => v.id === Prefs.keyVariant)?.name ?? qsTr("Usual")
        onRequested: {
            const usual = qsTr("Usual");
            input.owner.pickRequested(qsTr("Variant"), [usual].concat(input.variants.map(v => v.name)), value,
                name => Prefs.keyVariant = name === usual ? "" : input.variants.find(v => v.name === name).id);
        }
    }
    ChoiceRow {
        width: parent.width
        label: qsTr("Held keys repeat")
        options: [
            { value: 15, label: qsTr("Slowly") },
            { value: 25, label: qsTr("Normal") },
            { value: 40, label: qsTr("Fast") },
            { value: 60, label: qsTr("Very fast") }
        ]
        current: Prefs.keyRate
        onPicked: value => Prefs.keyRate = value
    }
    ChoiceRow {
        width: parent.width
        label: qsTr("Pause before that")
        options: [
            { value: 250, label: qsTr("Short") },
            { value: 450, label: qsTr("Normal") },
            { value: 700, label: qsTr("Long") }
        ]
        current: Prefs.keyDelay
        onPicked: value => Prefs.keyDelay = value
    }
    TextField { width: parent.width; placeholder: qsTr("Try it here") }

    SwitchRow {
        width: parent.width
        label: qsTr("Remember what was copied")
        detail: qsTr("The last texts until you log out, with Super + V. Never the ones a password manager marks")
        on: Prefs.clipHistory
        onToggled: Prefs.clipHistory = !Prefs.clipHistory
    }
    SwitchRow {
        width: parent.width
        label: qsTr("Remember files")
        detail: qsTr("The search and the files offer what you used last")
        on: Prefs.recentFiles
        onToggled: {
            Prefs.recentFiles = !on;
            Prefs.openedFiles = [];
        }
    }
    Heading { text: qsTr("Mouse and touchpad"); height: 30 }
    Panel {
        width: parent.width
        height: 104
        SliderRow {
            x: 14; y: 6
            width: parent.width - 28
            label: qsTr("Pointer")
            step: 0.05
            value: (Prefs.pointerSpeed + 1) / 2
            text: Fmt.percent(value * 100)
            onMoved: value => Prefs.pointerSpeed = Math.round((value * 2 - 1) * 100) / 100
        }
        SliderRow {
            x: 14; y: 52
            width: parent.width - 28
            label: qsTr("Scrolling")
            step: 0.05
            // 1 is what the device sends, the middle of the slider.
            value: Math.log2(Prefs.scrollSpeed) / 4 + 0.5
            text: Fmt.unit(Prefs.scrollSpeed, 1, "×")
            onMoved: value => Prefs.scrollSpeed = Math.round(Math.pow(2, (value - 0.5) * 4) * 100) / 100
        }
    }
    SwitchRow {
        width: parent.width
        label: qsTr("Same speed all the time")
        detail: qsTr("The pointer moves exactly like the hand, better for games")
        on: Prefs.pointerSteady
        onToggled: Prefs.pointerSteady = !on
    }
    SwitchRow {
        width: parent.width
        label: qsTr("The page follows the fingers")
        detail: qsTr("Scrolling like on a phone")
        on: Prefs.scrollNatural
        onToggled: Prefs.scrollNatural = !on
    }
    SwitchRow {
        width: parent.width
        label: qsTr("Swap left and right")
        on: Prefs.leftHanded
        onToggled: Prefs.leftHanded = !on
    }
}
