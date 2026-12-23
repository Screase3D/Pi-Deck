import QtQuick
import PiDeck

Rectangle {
    id: header

    // List of `id` and `label`.
    property var tabs: []
    property string current
    property bool overPicture: false
    signal opened(string id)
    signal updateRequested

    height: 60
    color: overPicture ? Qt.rgba(20 / 255, 20 / 255, 19 / 255, 0.78) : Theme.ground

    DeckText {
        id: brand
        anchors { left: parent.left; leftMargin: Theme.margin; verticalCenter: parent.verticalCenter }
        textFormat: Text.StyledText
        text: "PI<font color=\"" + Theme.accent + "\">//</font>DECK"
        font.family: Theme.display
        font.weight: Font.ExtraBold
        font.pixelSize: 22
        font.letterSpacing: -0.5
        Accessible.ignored: true
    }
    Row {
        id: nav
        anchors { left: brand.right; leftMargin: 18; top: parent.top; bottom: parent.bottom }
        Repeater {
            model: header.tabs
            Item {
                id: tab
                required property var modelData
                readonly property bool active: modelData.id === header.current
                width: label.implicitWidth + 28
                height: nav.height
                activeFocusOnTab: true
                Accessible.role: Accessible.PageTab
                Accessible.name: modelData.label
                Accessible.selected: active
                Keys.onReturnPressed: header.opened(modelData.id)
                Keys.onEnterPressed: header.opened(modelData.id)

                DeckText {
                    id: label
                    anchors.centerIn: parent
                    text: tab.modelData.label
                    color: tab.active ? Theme.text : Theme.quiet
                    font.family: Theme.display
                    font.weight: Font.Medium
                    font.pixelSize: 15
                }
                Rectangle {
                    anchors.bottom: parent.bottom
                    width: parent.width
                    height: 3
                    color: Theme.accent
                    visible: tab.active
                }
                TapHandler { onTapped: header.opened(tab.modelData.id) }
                FocusRing { anchors.margins: 6; radius: 8 }
            }
        }
    }
    Row {
        anchors { right: parent.right; rightMargin: Theme.margin; verticalCenter: parent.verticalCenter }
        spacing: 14
        DeckButton {
            anchors.verticalCenter: parent.verticalCenter
            height: 40
            padding: 14
            fontSize: 14
            visible: !!Daemon.update.offered && Daemon.update.phase === "idle"
            text: qsTr("Update %1").arg(Daemon.update.offered?.version ?? "")
            onClicked: header.updateRequested()
        }
        DeckText {
            anchors.verticalCenter: parent.verticalCenter
            text: Daemon.connected ? Fmt.temperature(Daemon.snapshot.temp_c) : qsTr("No service")
            color: Daemon.connected ? Theme.text : Theme.errorText
            font.family: Theme.display
            font.weight: Font.Medium
            font.pixelSize: 15
        }
        DeckText {
            id: time
            anchors.verticalCenter: parent.verticalCenter
            font.family: Theme.display
            font.weight: Font.Bold
            font.pixelSize: 15
            Timer {
                interval: 1000
                running: true
                repeat: true
                triggeredOnStart: true
                onTriggered: time.text = Qt.formatTime(new Date(), "hh:mm")
            }
        }
    }
}
