import QtQuick
import PiDeck

// A program of the catalogue. The whole card is one button.
Rectangle {
    id: card

    property var app: ({})
    readonly property var job: Daemon.appStatus
    readonly property bool working: job.app === app.id && job.phase !== undefined && job.phase !== "idle"
    // Another one is installed before.
    property bool waiting: false
    signal activated

    radius: Theme.radius
    color: Theme.surface
    border.color: working ? Theme.accent : Theme.line
    scale: tap.down ? 0.98 : 1
    activeFocusOnTab: true
    Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }
    Behavior on border.color { ColorAnimation { duration: Theme.normal } }

    Accessible.role: Accessible.Button
    Accessible.name: (app.name ?? "") + ", " + mark.text
    Accessible.onPressAction: card.activated()
    Keys.onPressed: event => {
        if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
            event.accepted = true;
            card.activated();
        }
    }

    Column {
        anchors { left: parent.left; leftMargin: 16; right: parent.right; rightMargin: 12; top: parent.top; topMargin: 13 }
        spacing: 3
        DeckText {
            width: parent.width
            text: card.app.name ?? ""
            font.pixelSize: 17
            font.weight: Font.DemiBold
        }
        DeckText {
            width: parent.width
            text: (Qt.locale().name.startsWith("de") ? card.app.de : card.app.en) ?? ""
            color: Theme.quiet
            font.pixelSize: 14
        }
    }
    DeckText {
        id: mark
        anchors { left: parent.left; leftMargin: 16; bottom: parent.bottom; bottomMargin: 12 }
        visible: !card.working
        text: card.app.installed ? "✓ " + qsTr("Installed") : card.waiting ? qsTr("Waits for its turn") : qsTr("Install")
        color: card.app.installed ? Theme.quiet : Theme.accent
        font.pixelSize: 14
        font.weight: Font.DemiBold
    }
    DeckText {
        anchors { right: parent.right; rightMargin: 14; bottom: parent.bottom; bottomMargin: 12 }
        visible: !card.working
        text: card.app.origin === "flathub" ? "Flathub" : ["download", "home"].includes(card.app.origin) ? qsTr("From the maker") : card.app.origin === "github" ? "GitHub" : ""
        color: Theme.quiet
        font.pixelSize: 12
    }
    // Without a number from the tool the bars run through.
    Item {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 14 }
        height: 16
        visible: card.working
        clip: true
        SlashMeter {
            anchors.fill: parent
            bars: 18
            colors: [Theme.accent]
            limits: []
            value: card.working ? (card.job.progress ?? 0) / 100 : 0
        }
        Rectangle {
            visible: card.working && (card.job.progress === undefined || card.job.progress === null)
            width: 60
            height: parent.height
            color: Theme.accent
            opacity: 0.75
            transform: Matrix4x4 { matrix: Qt.matrix4x4(1, -0.36, 0, 3, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1) }
            antialiasing: true
            NumberAnimation on x {
                running: card.working && card.visible && Theme.motion
                loops: Animation.Infinite
                from: -70
                to: card.width
                duration: 1500
            }
        }
    }
    Tap {
        id: tap
        onHit: {
            card.forceActiveFocus();
            card.activated();
        }
    }
}
