import QtQuick
import PiDeck

// Reminds on every page that the deck runs on trial or is about to restart.
Rectangle {
    id: banner

    property bool shown: false
    readonly property var boot: Daemon.boot
    readonly property bool restarting: boot.restart_in !== undefined && boot.restart_in !== null
    readonly property bool searching: !!boot.tuner && boot.tuner.stage !== "finished"
    readonly property bool wanted: shown && (restarting || searching || !!boot.trial?.running)
    signal openRequested

    height: 64
    color: Theme.raised
    visible: shown || opacity > 0
    opacity: wanted ? 1 : 0
    transform: Translate { y: (1 - banner.opacity) * 32 }
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { width: parent.width; height: 2; color: Theme.accent }
    MouseArea { anchors.fill: parent }
    DeckText {
        anchors { left: parent.left; leftMargin: Theme.margin; right: buttons.left; rightMargin: 16; verticalCenter: parent.verticalCenter }
        text: banner.restarting ? qsTr("The deck restarts in %1 s").arg(banner.boot.restart_in)
            : banner.searching ? qsTr("Pi-Deck is looking for the highest clock")
            : qsTr("Trial start with %1. Does everything run well?").arg(Fmt.boot(banner.boot.trial?.config))
        font.weight: Font.DemiBold
    }
    Row {
        id: buttons
        anchors { right: parent.right; rightMargin: Theme.margin; verticalCenter: parent.verticalCenter }
        spacing: 8
        DeckButton {
            visible: banner.restarting || banner.searching
            text: qsTr("Stop")
            onClicked: Daemon.cancelBoot()
        }
        DeckButton {
            visible: !banner.restarting
            text: qsTr("Show")
            onClicked: banner.openRequested()
        }
        DeckButton {
            visible: !banner.restarting && !banner.searching
            primary: true
            text: qsTr("Keep")
            onClicked: Daemon.keepBoot()
        }
    }
}
