import QtQuick
import PiDeck

// The time in the dark while nobody uses the deck. It wanders a bit, so that
// nothing burns into the screen.
Item {
    id: rest

    property bool shown: false
    property date now: new Date()
    readonly property int minute: now.getHours() * 60 + now.getMinutes()
    // Red light keeps the eyes used to the dark.
    readonly property var tones: ({ accent: Theme.night.accent, white: "#f5f4ef", red: "#c8372d" })

    visible: opacity > 0
    opacity: shown ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: rest.shown ? 3 * Theme.slow : Theme.quick } }
    Timer { interval: 1000; repeat: true; running: rest.shown; triggeredOnStart: true; onTriggered: if (new Date().getMinutes() !== rest.now.getMinutes() || !rest.visible) rest.now = new Date() }

    Rectangle { anchors.fill: parent; color: "black" }
    Loader {
        anchors.fill: parent
        active: rest.visible
        sourceComponent: ClockFace {
            kind: Prefs.restStyle
            now: rest.now
            tone: rest.tones[Prefs.restTone] ?? rest.tones.accent
            opacity: Prefs.restGlow / 100
            driftX: Math.sin(rest.minute * 0.9) * (kind === "flip" ? 90 : 120)
            driftY: Math.cos(rest.minute * 0.7) * 60
        }
    }
}
