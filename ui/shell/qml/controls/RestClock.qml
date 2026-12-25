import QtQuick
import PiDeck

// The time in the dark while nobody uses the deck. It wanders a bit, so that
// nothing burns into the screen.
Item {
    id: rest

    property bool shown: false
    property date now: new Date()
    readonly property int minute: now.getHours() * 60 + now.getMinutes()

    visible: opacity > 0
    opacity: shown ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: rest.shown ? 3 * Theme.slow : Theme.quick } }
    Timer { interval: 1000; repeat: true; running: rest.shown; triggeredOnStart: true; onTriggered: if (new Date().getMinutes() !== rest.now.getMinutes() || !rest.visible) rest.now = new Date() }

    Rectangle { anchors.fill: parent; color: "black" }
    Column {
        x: (rest.width - width) / 2 + Math.sin(rest.minute * 0.9) * 120
        y: (rest.height - height) / 2 + Math.cos(rest.minute * 0.7) * 70
        spacing: 2
        DeckText {
            anchors.horizontalCenter: parent.horizontalCenter
            text: Qt.formatTime(rest.now, "hh:mm")
            color: Theme.accent
            font.family: Theme.display
            font.weight: Font.ExtraBold
            font.pixelSize: 150
            font.letterSpacing: -6
        }
        DeckText {
            anchors.horizontalCenter: parent.horizontalCenter
            text: rest.now.toLocaleDateString(Qt.locale(), Locale.LongFormat) + (Weather.now.temp !== undefined ? "  ·  " + Math.round(Weather.now.temp) + "°" : "")
            color: "#a8a297"
            font.pixelSize: 20
        }
    }
}
