import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal inputRequested(var question, var callback)
    signal confirmRequested(string title, string text, string action, var callback)
    readonly property var hints: [
        { key: "Enter", label: qsTr("Connect") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: Network.scanning ? qsTr("Looking for networks …") : ""
    readonly property bool usable: Network.wifiPresent && Network.wifiOn

    onShownChanged: if (shown && usable) Network.scan()
    onUsableChanged: if (shown && usable) Network.scan()

    function askFor(name: string, problem: string): void {
        page.inputRequested({
            title: name, text: qsTr("The password is kept by the system, so that the Wi-Fi is there right after switching on."),
            action: qsTr("Connect"), placeholder: qsTr("Password of the Wi-Fi"), secret: true, problem: problem,
            check: text => text.length < 8 ? qsTr("A Wi-Fi password has at least 8 characters.") : ""
        }, password => Network.connectTo(name, password));
    }
    function choose(network: var): void {
        if (network.active || !network.usable || Network.connecting !== "")
            return;
        if (network.secured && !network.known)
            askFor(network.name, "");
        else
            Network.connectTo(network.name, "");
    }
    Connections {
        target: Network
        function onJoinFailed(name: string, reason: string): void {
            if (!page.shown)
                return;
            if (reason === "password")
                page.askFor(name, qsTr("That was not the right one."));
        }
    }

    Panel {
        id: main
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68 }
        height: 422
        ListView {
            id: list
            anchors { fill: parent; margins: 6 }
            topMargin: 6
            bottomMargin: 6
            clip: true
            spacing: 6
            keyNavigationEnabled: false
            model: page.usable ? Network.networks : []
            delegate: Rectangle {
                id: entry
                required property var modelData
                readonly property bool busy: Network.connecting === modelData.name
                x: 6
                width: list.width - 12
                height: 60
                radius: Theme.buttonRadius
                color: modelData.active ? Theme.raised : "transparent"
                border.color: modelData.active ? Theme.accent : Theme.line
                opacity: modelData.usable ? 1 : 0.5
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: modelData.name + ", " + state.text
                Accessible.onPressAction: page.choose(modelData)
                Keys.onPressed: event => {
                    if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
                        event.accepted = true;
                        page.choose(modelData);
                    }
                }
                Row {
                    id: bars
                    anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter }
                    spacing: 3
                    Repeater {
                        model: 4
                        Rectangle {
                            required property int index
                            anchors.bottom: parent.bottom
                            width: 5
                            height: 7 + index * 5
                            radius: 1.5
                            color: entry.modelData.strength > index * 24 ? Theme.text : Theme.empty
                        }
                    }
                }
                DeckText {
                    anchors { left: bars.right; leftMargin: 16; right: state.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
                    text: entry.modelData.name
                    font.weight: Font.DemiBold
                }
                DeckText {
                    id: state
                    anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
                    font.pixelSize: 15
                    color: entry.modelData.active ? Theme.accent : Theme.quiet
                    text: entry.busy ? qsTr("Connecting …") : entry.modelData.active ? qsTr("Connected") : !entry.modelData.usable ? qsTr("Company network")
                        : entry.modelData.known ? qsTr("Known") : entry.modelData.secured ? qsTr("With password") : qsTr("Open")
                }
                Tap {
                    onHit: {
                        entry.forceActiveFocus();
                        page.choose(entry.modelData);
                    }
                }
            }
        }
        DeckText {
            anchors.centerIn: parent
            visible: list.count === 0
            color: Theme.quiet
            text: !Network.wifiPresent ? qsTr("No Wi-Fi adapter found.") : !Network.wifiOn ? qsTr("The Wi-Fi is switched off.")
                : Network.scanning ? qsTr("Looking for networks …") : qsTr("No network in reach.")
        }
    }

    Panel {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: main.top }
        width: 316
        height: 422
        Column {
            id: facts
            x: 16; y: 14
            width: parent.width - 32
            Heading { text: qsTr("Connection"); height: 32 }
            ValueRow {
                width: parent.width
                label: qsTr("Way")
                value: Network.kind === "wifi" ? qsTr("Wi-Fi") : Network.kind === "ethernet" ? qsTr("Network cable") : qsTr("none")
            }
            ValueRow { width: parent.width; visible: Network.kind === "wifi"; label: qsTr("Name"); value: Network.name }
            ValueRow {
                width: parent.width
                visible: Network.kind === "wifi"
                label: qsTr("Strength")
                value: Fmt.percent(Network.strength) + (Network.band ? " · " + Fmt.unit(Network.band, Network.band % 1 ? 1 : 0, "GHz") : "")
            }
            ValueRow { width: parent.width; visible: Network.address !== ""; label: qsTr("Address"); value: Network.address }
        }
        DeckText {
            anchors { left: facts.left; right: facts.right; top: facts.bottom; topMargin: 10 }
            visible: Network.keyWithDesktop
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            lineHeight: 1.2
            color: Theme.quiet
            font.pixelSize: 15
            text: qsTr("The password lies with the desktop. Without the desktop the deck could not connect by itself.")
        }
        Column {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
            spacing: 8
            DeckButton {
                width: parent.width
                visible: Network.keyWithDesktop
                primary: true
                text: qsTr("Keep it in the system")
                onClicked: page.askFor(Network.name, "")
            }
            DeckButton {
                width: parent.width
                visible: Network.kind === "wifi"
                text: qsTr("Forget this network")
                onClicked: {
                    const name = Network.name;
                    page.confirmRequested(qsTr("Forget %1?").arg(name), qsTr("The deck disconnects and needs the password again next time."), qsTr("Forget"), () => Network.forget(name));
                }
            }
            DeckButton {
                width: parent.width
                enabled: page.usable && !Network.scanning
                text: qsTr("Look again")
                onClicked: Network.scan()
            }
            SwitchRow {
                width: parent.width
                enabled: Network.wifiPresent
                label: qsTr("Wi-Fi")
                on: Network.wifiOn
                onToggled: Network.wifiOn = !Network.wifiOn
            }
        }
    }
}
