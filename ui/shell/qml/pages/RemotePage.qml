import QtQuick
import PiDeck

// The deck in the browser of a computer or a phone.
Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal openRequested(string id)
    signal offerRequested(string title, string text, string action, var callback)
    readonly property var hints: [
        { key: "Enter", label: qsTr("Choose") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: Remote.on ? qsTr("Only reachable in your own network and through your tunnel") : ""
    readonly property Item entry: toggle
    // The own session is needed for all of this.
    readonly property bool possible: Desk.alone || Session.simulated

    onShownChanged: {
        if (shown) {
            Daemon.loadTweaks();
            Remote.look();
            Exchange.look();
        }
    }
    // Another Wi-Fi brings another address.
    Timer { interval: 5000; repeat: true; running: page.shown && Remote.on; onTriggered: { Remote.look(); Exchange.look(); } }

    readonly property var gate: (Daemon.tweaks.tweaks ?? []).find(t => t.id === "phone-door") ?? ({ on: false, possible: false })
    readonly property var hurdle: !possible ? { icon: "info", title: qsTr("Only without a desktop"), text: qsTr("This needs Pi-Deck as the interface of the deck. You choose it under Settings, Device."), action: "" }
        : !Remote.capable ? { icon: "download", title: qsTr("The screen cannot be shown yet"), text: qsTr("A small program from Debian is missing. Touch pad and controller work without it."), action: qsTr("Install") }
        : !Remote.on ? null
        : gate.possible && !gate.on ? { icon: "lock", title: qsTr("The firewall lets nobody in"), text: qsTr("It is opened for the ports 8475 and 8476 only, the history takes it back."), action: qsTr("Let in") }
        : Remote.fault === "port" ? { icon: "info", title: qsTr("Another program uses port 8476"), text: qsTr("It tries again by itself."), action: "" }
        : Remote.fault !== "" ? { icon: "info", title: qsTr("It could not be started"), text: Remote.fault, action: "" }
        : shared ? { icon: "warning", title: Fmt.finding(shared).title, text: Fmt.finding(shared).detail, action: "" }
        : Exchange.detour !== "" ? { icon: "globe", title: qsTr("The tunnel “%1” carries off the answers").arg(tunnels[0]?.name ?? Exchange.detour), text: qsTr("It claims your own network for itself, so nobody in it gets an answer."), action: tunnels.length > 0 ? qsTr("Disconnect") : "" }
        : Remote.ready && Remote.address === "" ? { icon: "wifi", title: qsTr("The deck is in no network"), text: qsTr("Connect it with the Wi-Fi first."), action: "" }
        : null
    function clear(): void {
        if (!Remote.capable)
            Daemon.carryOut({ do: "add-parts" });
        else if (gate.possible && !gate.on)
            Daemon.change("tweak", { id: "phone-door", on: true });
        else
            tunnels.forEach(t => Tunnels.set(t.id, false));
    }
    // Somebody else has the address of the deck.
    readonly property var shared: Daemon.findings.find(f => f.kind === "address-conflict")
    readonly property var tunnels: Tunnels.list.filter(t => t.on)
    Connections {
        target: Tunnels
        function onListChanged(): void { Exchange.look(); }
    }
    Connections {
        target: Daemon
        function onProgramsMoved(): void { Remote.look(); }
    }

    Panel {
        id: main
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68 }
        height: 422
        Rectangle {
            id: frame
            x: 16; y: 16
            width: 216; height: 216
            radius: 12
            color: Remote.link ? "white" : Theme.raised
            Behavior on color { ColorAnimation { duration: Theme.normal } }
            Image {
                anchors { fill: parent; margins: 6 }
                source: Remote.link ? "image://qr/" + encodeURIComponent(Remote.link) : ""
                // One pixel per module, enlarged without blurring.
                smooth: false
                cache: false
                visible: Remote.link !== ""
                fillMode: Image.PreserveAspectFit
                Accessible.role: Accessible.Graphic
                Accessible.name: qsTr("Code for the camera of the phone")
            }
            Glyph { anchors.centerIn: parent; visible: Remote.link === ""; name: "phone"; tone: Theme.quiet; size: 76 }
        }
        Column {
            anchors { left: frame.right; leftMargin: 20; right: parent.right; rightMargin: 16; top: frame.top; topMargin: 2 }
            spacing: 9
            Heading {
                width: parent.width
                text: Remote.link ? qsTr("Open it in a browser") : qsTr("The deck from elsewhere")
                font.pixelSize: 24
            }
            DeckText {
                width: parent.width
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                lineHeight: 1.2
                color: Theme.quiet
                font.pixelSize: 15
                text: Remote.link ? qsTr("On a computer type the address, on a phone point the camera at the code. The first time the browser warns, because the deck vouches for itself. Go on anyway.")
                                  : qsTr("See and use this screen on a computer, or make your phone a touch pad, a keyboard and a controller. Nothing has to be installed there.")
            }
            Column {
                visible: Remote.link !== ""
                DeckText { text: Remote.address; font.family: Theme.display; font.weight: Font.Bold; font.pixelSize: 17 }
                DeckText {
                    objectName: "remoteCode"
                    text: Remote.locked > 0 ? qsTr("Too many wrong codes, wait %1 s").arg(Remote.locked) : Remote.code.slice(0, 3) + " " + Remote.code.slice(3)
                    color: Remote.locked > 0 ? Theme.errorText : Theme.accent
                    font.family: Remote.locked > 0 ? Theme.body : Theme.display
                    font.weight: Font.ExtraBold
                    font.pixelSize: Remote.locked > 0 ? 15 : 28
                }
            }
        }
        // Who is there right now.
        Column {
            id: here
            anchors { left: parent.left; right: parent.right; top: frame.bottom; margins: 16 }
            spacing: 6
            Repeater {
                model: Remote.visitors.length
                Item {
                    required property int index
                    readonly property var one: Remote.visitors[index] ?? ({})
                    width: here.width
                    height: 30
                    visible: index < 3
                    Rectangle { x: 2; anchors.verticalCenter: parent.verticalCenter; width: 9; height: 9; radius: 5; color: Theme.accent }
                    DeckText { anchors { left: parent.left; leftMargin: 22; right: what.left; rightMargin: 8; verticalCenter: parent.verticalCenter } text: parent.one.name ?? ""; font.pixelSize: 15; font.weight: Font.DemiBold }
                    DeckText { id: what; anchors { right: parent.right; verticalCenter: parent.verticalCenter } text: parent.one.kind === "screen" ? qsTr("sees the screen") : qsTr("connected"); color: Theme.quiet; font.pixelSize: 14 }
                }
            }
        }
        Rectangle {
            objectName: "hurdle"
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 12 }
            visible: page.hurdle !== null
            height: Math.max(66, words.height + 24)
            radius: Theme.buttonRadius
            color: Theme.raised
            border.color: Theme.line
            Glyph { id: mark; anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter } name: page.hurdle?.icon ?? "info"; size: 26; tone: Theme.accent }
            Column {
                id: words
                anchors { left: mark.right; leftMargin: 14; right: remedy.visible ? remedy.left : parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                spacing: 2
                DeckText { width: parent.width; text: page.hurdle?.title ?? ""; font.weight: Font.DemiBold; font.pixelSize: 15; wrapMode: Text.Wrap; elide: Text.ElideNone }
                DeckText { width: parent.width; text: page.hurdle?.text ?? ""; color: Theme.quiet; font.pixelSize: 14; wrapMode: Text.Wrap; elide: Text.ElideNone }
            }
            DeckButton {
                id: remedy
                anchors { right: parent.right; rightMargin: 9; verticalCenter: parent.verticalCenter }
                visible: (page.hurdle?.action ?? "") !== ""
                enabled: Daemon.connected && (Daemon.appStatus.phase ?? "idle") === "idle"
                height: 48
                text: page.hurdle?.action ?? ""
                onClicked: page.clear()
            }
        }
    }

    Column {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: main.top }
        width: 316
        spacing: 8
        SwitchRow {
            id: toggle
            objectName: "remote"
            width: parent.width
            label: qsTr("Let devices in")
            detail: qsTr("Stays on after a restart")
            enabled: page.possible
            on: Prefs.remote
            onToggled: Prefs.remote = !Prefs.remote
        }
        Panel {
            width: parent.width
            height: main.height - 70
            Heading { x: 16; y: 12; text: qsTr("Known devices") }
            DeckText {
                anchors { left: parent.left; right: parent.right; margins: 16; top: parent.top; topMargin: 48 }
                visible: Remote.known.length === 0
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                lineHeight: 1.2
                color: Theme.quiet
                font.pixelSize: 15
                text: qsTr("Whoever has entered the code once may come back without it. You can take that away here.")
            }
            ListView {
                id: known
                anchors { fill: parent; margins: 10; topMargin: 46 }
                clip: true
                spacing: 6
                keyNavigationEnabled: false
                interactive: contentHeight > height
                boundsBehavior: Flickable.StopAtBounds
                model: Remote.known
                delegate: Rectangle {
                    id: device
                    required property var modelData
                    width: known.width
                    height: 54
                    radius: Theme.buttonRadius
                    color: Theme.raised
                    Column {
                        anchors { left: parent.left; leftMargin: 12; right: gone.left; verticalCenter: parent.verticalCenter }
                        DeckText { width: parent.width; text: device.modelData.name; font.pixelSize: 15; font.weight: Font.DemiBold }
                        DeckText { width: parent.width; text: Fmt.moment(device.modelData.last * 1000); color: Theme.quiet; font.pixelSize: 13 }
                    }
                    DeckButton {
                        id: gone
                        objectName: "forget"
                        anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                        width: 46; height: 46
                        padding: 0
                        icon: "close"
                        color: "transparent"
                        border.width: 0
                        Accessible.name: qsTr("Forget %1").arg(device.modelData.name)
                        onClicked: page.offerRequested(qsTr("Forget %1?").arg(device.modelData.name), qsTr("It is thrown out at once and needs a new code to come back."), qsTr("Forget"), () => Remote.forget(device.modelData.id))
                    }
                }
            }
        }
    }
}
