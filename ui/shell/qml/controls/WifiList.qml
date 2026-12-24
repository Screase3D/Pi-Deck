import QtQuick
import PiDeck

// Networks in reach. A touch joins one, and asks for the password first if it
// has to.
Item {
    id: wifi

    // Only a list the user looks at asks again after a wrong password.
    property bool shown: false
    readonly property bool usable: Network.wifiPresent && Network.wifiOn
    signal inputRequested(var question, var callback)

    onShownChanged: if (shown && usable) Network.scan()
    onUsableChanged: if (shown && usable) Network.scan()
    Component.onCompleted: if (shown && usable) Network.scan()

    function askFor(name: string, problem: string): void {
        wifi.inputRequested({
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
            if (wifi.shown && reason === "password")
                wifi.askFor(name, qsTr("That was not the right one."));
        }
    }

    ListView {
        id: list
        anchors.fill: parent
        topMargin: 6
        bottomMargin: 6
        clip: true
        spacing: 6
        keyNavigationEnabled: false
        model: wifi.usable ? Network.networks : []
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
            Accessible.onPressAction: wifi.choose(modelData)
            Keys.onPressed: event => {
                if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
                    event.accepted = true;
                    wifi.choose(modelData);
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
                    wifi.choose(entry.modelData);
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
