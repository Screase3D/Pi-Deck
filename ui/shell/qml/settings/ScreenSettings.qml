import QtQuick
import PiDeck

// One screen: the one of the deck or whatever is plugged in.
Column {
    id: screen

    required property var output
    // With several screens each one needs its name.
    property bool several: false
    signal wished(var wish)

    spacing: 8
    readonly property var now: ({ on: output.on, scale: output.scale, turn: output.turn, mode: output.mode })
    function change(part: var): void { wished(Object.assign({}, now, part)); }
    function modeName(mode: var): string {
        return mode ? mode[0] + " × " + mode[1] + (mode[2] ? ", " + Fmt.unit(mode[2] / 1000, 0, "Hz") : "") : Fmt.none;
    }

    Heading { visible: screen.several; text: screen.output.title || screen.output.name; height: 30 }
    SwitchRow {
        width: parent.width
        visible: screen.several
        label: qsTr("In use")
        on: screen.output.on
        onToggled: screen.change({ on: !on })
    }
    ChoiceRow {
        width: parent.width
        visible: screen.output.on
        label: qsTr("Size of programs")
        detail: qsTr("Smaller means more room, Pi-Deck itself stays the same")
        options: [
            { value: 0.7, label: "70 %" }, { value: 0.8, label: "80 %" }, { value: 0.9, label: "90 %" },
            { value: 1, label: "100 %" }, { value: 1.25, label: "125 %" }, { value: 1.5, label: "150 %" }
        ]
        // The compositor only knows steps of 1/120.
        current: options.find(o => Math.abs(o.value - screen.output.scale) < 0.02)?.value
        onPicked: value => screen.change({ scale: value })
    }
    ChoiceRow {
        width: parent.width
        visible: screen.output.on
        label: qsTr("Turned by")
        options: [{ value: 0, label: "0°" }, { value: 90, label: "90°" }, { value: 180, label: "180°" }, { value: 270, label: "270°" }]
        current: screen.output.turn
        onPicked: value => screen.change({ turn: value })
    }
    ActionRow {
        width: parent.width
        visible: screen.output.on && screen.output.modes.length > 1
        label: qsTr("Resolution")
        value: screen.modeName(screen.output.mode)
        onRequested: {
            const names = screen.output.modes.map(m => screen.modeName(m));
            screen.modesRequested(names, value, name => screen.change({ mode: screen.output.modes[names.indexOf(name)] }));
        }
    }
    signal modesRequested(var names, string current, var callback)
}
