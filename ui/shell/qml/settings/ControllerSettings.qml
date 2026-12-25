import QtQuick
import PiDeck

Column {
    id: pads

    required property var owner

    spacing: 8

    SwitchRow {
        width: parent.width
        label: qsTr("Controller")
        detail: qsTr("Cross and buttons lead through Pi-Deck, the one in the middle opens the quick menu")
        on: Prefs.controller
        onToggled: Prefs.controller = !on
    }
    SwitchRow {
        width: parent.width
        enabled: Prefs.controller
        label: qsTr("The right button confirms")
        detail: qsTr("As on controllers of Nintendo, only in Pi-Deck itself")
        on: Prefs.controllerSwap
        onToggled: Prefs.controllerSwap = !on
    }
    Heading { text: qsTr("Connected"); height: 30 }
    Repeater {
        model: Controllers.devices
        ActionRow {
            required property var modelData
            width: pads.width
            label: modelData.name
            action: qsTr("Try it out")
            onRequested: pads.owner.controllerRequested("", modelData.name)
        }
    }
    ActionRow {
        width: parent.width
        visible: Controllers.devices.length === 0 || Session.simulated
        label: Controllers.devices.length === 0 ? qsTr("No controller yet") : qsTr("Another one")
        detail: qsTr("Over USB it is there at once, without a cable it is paired first")
        action: qsTr("Bluetooth")
        onRequested: pads.owner.group = "bluetooth"
    }

    Heading { visible: Desk.alone || Session.simulated; text: qsTr("In other programs"); height: 30 }
    SwitchRow {
        width: parent.width
        visible: Desk.alone || Session.simulated
        label: qsTr("Mouse in programs")
        detail: ControllerMaps.presetDetails.mouse
        on: Prefs.controllerMouse
        onToggled: Prefs.controllerMouse = !on
    }
    Panel {
        width: parent.width
        height: 58
        visible: Desk.alone || Session.simulated
        SliderRow {
            anchors { fill: parent; leftMargin: 14; rightMargin: 14 }
            room: 170
            label: qsTr("Speed of the pointer")
            from: 0.15
            step: 0.05
            value: Prefs.controllerSpeed / 2
            text: Fmt.percent(Prefs.controllerSpeed * 100)
            onMoved: value => Prefs.controllerSpeed = Math.round(value * 40) / 20
        }
    }
    ActionRow {
        objectName: "gamesMap"
        width: parent.width
        visible: Desk.alone || Session.simulated
        label: qsTr("Games")
        detail: qsTr("For all that have no buttons of their own")
        value: ControllerMaps.presetNames[ControllerMaps.of("games").preset] ?? ""
        onRequested: pads.owner.controllerRequested("games", qsTr("Buttons in games"))
    }
    Repeater {
        model: Desk.alone || Session.simulated ? Object.keys(ControllerMaps.all).filter(k => k !== "games") : []
        ActionRow {
            required property string modelData
            readonly property string name: Programs.list.find(p => p.id === modelData)?.name ?? modelData
            width: pads.width
            label: name
            value: ControllerMaps.presetNames[ControllerMaps.of(modelData).preset] ?? ""
            onRequested: pads.owner.menuRequested(name, "", [
                { id: "change", icon: "edit", label: qsTr("Change the buttons") },
                { id: "drop", icon: "trash", label: qsTr("Like all others") }
            ], id => id === "drop" ? ControllerMaps.set(modelData, null) : pads.owner.controllerRequested(modelData, name), null)
        }
    }
    DeckButton {
        visible: Desk.alone || Session.simulated
        height: 50
        icon: "plus"
        text: qsTr("Buttons for one program")
        onClicked: {
            const names = Programs.list.map(p => p.name);
            pads.owner.pickRequested(qsTr("For which program?"), names, "", name => {
                const one = Programs.list[names.indexOf(name)];
                if (!ControllerMaps.all[one.id])
                    ControllerMaps.set(one.id, one.game ? ControllerMaps.of("games") : ControllerMaps.presets.mouse);
                pads.owner.controllerRequested(one.id, one.name);
            });
        }
    }
}
