import QtQuick
import PiDeck

Column {
    id: bluetooth

    required property var owner

    spacing: 8
    Component.onCompleted: search(true)
    Component.onDestruction: search(false)
    function search(wanted: bool): void {
        if (Bluetooth.present && (Bluetooth.on || !wanted))
            Bluetooth.searching = wanted;
    }
    // After a while, so that it does not cost power for nothing.
    Timer {
        running: Bluetooth.searching
        interval: 60000
        onTriggered: bluetooth.search(false)
    }
    readonly property var known: Bluetooth.devices.filter(d => d.known)
    readonly property var fresh: Bluetooth.devices.filter(d => !d.known)

    component Device: Rectangle {
        id: device
        required property var modelData
        width: bluetooth.width
        height: 62
        radius: Theme.buttonRadius
        color: Theme.surface
        border.color: modelData.connected ? Theme.accent : Theme.line
        Glyph {
            id: glyph
            anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter }
            name: device.modelData.kind
            tone: device.modelData.connected ? Theme.accent : Theme.quiet
            size: 26
        }
        Column {
            anchors { left: glyph.right; leftMargin: 14; right: buttons.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
            spacing: 2
            DeckText { width: parent.width; text: device.modelData.name; font.pixelSize: 15; font.weight: Font.DemiBold }
            DeckText {
                width: parent.width
                color: Theme.quiet
                font.pixelSize: 13
                text: {
                    const d = device.modelData;
                    const state = d.busy ? qsTr("Connecting …") : d.connected ? qsTr("Connected") : d.known ? qsTr("Known") : qsTr("New");
                    return d.battery >= 0 ? state + " · " + qsTr("Battery %1").arg(Fmt.percent(d.battery)) : state;
                }
            }
        }
        Row {
            id: buttons
            anchors { right: parent.right; rightMargin: 7; verticalCenter: parent.verticalCenter }
            spacing: 6
            DeckButton {
                enabled: !device.modelData.busy
                text: device.modelData.connected ? qsTr("Disconnect") : qsTr("Connect")
                onClicked: device.modelData.connected ? Bluetooth.disconnectFrom(device.modelData.path) : Bluetooth.connectTo(device.modelData.path)
            }
            DeckButton {
                visible: device.modelData.known
                width: 48
                padding: 0
                icon: "trash"
                Accessible.name: qsTr("Forget %1").arg(device.modelData.name)
                onClicked: {
                    const path = device.modelData.path;
                    bluetooth.owner.confirmRequested(qsTr("Forget %1?").arg(device.modelData.name), qsTr("To use it again it has to be connected like a new one."),
                        qsTr("Forget"), () => Bluetooth.forget(path));
                }
            }
        }
    }

    SwitchRow {
        width: parent.width
        enabled: Bluetooth.present
        label: qsTr("Bluetooth")
        detail: Bluetooth.present ? qsTr("Controllers, headphones, keyboards") : qsTr("No Bluetooth adapter found")
        on: Bluetooth.on
        onToggled: Bluetooth.on = !on
        onOnChanged: if (on) Qt.callLater(bluetooth.search, true)
    }
    Heading { visible: bluetooth.known.length > 0; text: qsTr("Your devices"); height: 30 }
    Repeater { model: Bluetooth.on ? bluetooth.known : []; Device {} }
    Item {
        width: parent.width
        height: 44
        visible: Bluetooth.on
        Heading { anchors.verticalCenter: parent.verticalCenter; text: qsTr("In reach") }
        DeckButton {
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            icon: Bluetooth.searching ? "stop" : "search"
            text: Bluetooth.searching ? qsTr("Searching …") : qsTr("Search")
            onClicked: bluetooth.search(!Bluetooth.searching)
        }
    }
    Repeater { model: Bluetooth.on ? bluetooth.fresh : []; Device {} }
    DeckText {
        width: parent.width
        visible: Bluetooth.on && bluetooth.fresh.length === 0
        wrapMode: Text.Wrap
        elide: Text.ElideNone
        lineHeight: 1.2
        color: Theme.quiet
        font.pixelSize: 15
        text: qsTr("Put the device into pairing mode. On an Xbox controller hold the small button at the top, on a PlayStation controller hold Share and PS together until the light flashes.")
    }
}
