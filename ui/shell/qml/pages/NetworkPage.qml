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
    // Somebody else has the address as well.
    readonly property bool shared: Daemon.findings.some(f => f.kind === "address-conflict")
    readonly property string note: Network.scanning ? qsTr("Looking for networks …") : ""

    Panel {
        id: main
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68 }
        height: 422
        WifiList {
            id: list
            objectName: "wifiList"
            anchors { fill: parent; margins: 6 }
            shown: page.shown
            onInputRequested: (question, callback) => page.inputRequested(question, callback)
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
            ValueRow { width: parent.width; visible: Network.address !== ""; label: qsTr("Address"); value: page.shared ? qsTr("%1, used twice").arg(Network.address) : Network.address; tone: page.shared ? Theme.errorText : Theme.text }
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
                onClicked: list.askFor(Network.name, "")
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
                enabled: list.usable && !Network.scanning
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
