import QtQuick
import PiDeck

// A timer that runs, with what is left of it.
Rectangle {
    id: row

    property var timer: ({})
    // Milliseconds since 1970, from whoever shows it.
    property real now: Date.now()
    readonly property int rest: Math.max(0, Math.ceil(((timer.ends ?? 0) - now) / 1000))

    implicitHeight: 54
    radius: Theme.buttonRadius
    color: Theme.raised
    border.color: Theme.line
    clip: true
    // What has passed already.
    Rectangle {
        anchors { left: parent.left; top: parent.top; bottom: parent.bottom; margins: 1 }
        width: (parent.width - 2) * Math.max(0, Math.min(1, 1 - row.rest / Math.max(1, row.timer.total ?? 1)))
        radius: parent.radius
        color: Theme.accent
        opacity: 0.18
    }
    DeckText {
        id: time
        anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter }
        text: Fmt.countdown(row.rest)
        font.family: Theme.display
        font.weight: Font.Bold
        font.pixelSize: 22
    }
    DeckText {
        anchors { left: time.right; leftMargin: 14; right: more.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
        text: row.timer.label ?? ""
        color: Theme.quiet
    }
    DeckButton {
        id: more
        anchors { right: end.left; rightMargin: 4; verticalCenter: parent.verticalCenter }
        height: 42
        padding: 12
        text: "+1 min"
        fontSize: 14
        onClicked: Timers.prolong(row.timer.id, 60)
    }
    DeckButton {
        id: end
        anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
        width: 42; height: 42
        padding: 0
        icon: "close"
        Accessible.name: qsTr("Stop the timer")
        onClicked: Timers.stop(row.timer.id)
    }
}
