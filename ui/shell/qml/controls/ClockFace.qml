import QtQuick
import PiDeck

// The time for the rest of the deck, in one of a few ways. Everything grows
// with the height, so the same face also fits on a small tile.
Item {
    id: face

    // Value of `Prefs.restStyle`.
    property string kind: "digital"
    property date now: new Date()
    property color tone: Theme.night.accent
    readonly property color soft: Theme.night.quiet
    readonly property real u: height / 600
    // Where the middle has wandered to.
    property real driftX: 0
    property real driftY: 0
    readonly property string day: now.toLocaleDateString(Qt.locale(), Locale.LongFormat)
    readonly property string outside: Weather.now.temp !== undefined ? Math.round(Weather.now.temp) + "°" : ""

    component Line: DeckText {
        property real size: 20
        elide: Text.ElideNone
        color: face.soft
        font.pixelSize: Math.max(1, Math.round(size * face.u))
    }

    Loader {
        x: (face.width - width) / 2 + face.driftX * face.u
        y: (face.height - height) / 2 + face.driftY * face.u
        sourceComponent: ({ flip: flip, analog: analog, words: words, values: values })[face.kind] ?? digital
    }

    Component {
        id: digital
        Column {
            spacing: 2 * face.u
            Line { anchors.horizontalCenter: parent.horizontalCenter; text: Qt.formatTime(face.now, "hh:mm"); size: 150; color: face.tone; font.family: Theme.display; font.weight: Font.ExtraBold; font.letterSpacing: -6 * face.u }
            Line { anchors.horizontalCenter: parent.horizontalCenter; text: face.day + (face.outside ? "  ·  " + face.outside : "") }
        }
    }
    Component {
        id: flip
        Column {
            spacing: 26 * face.u
            Row {
                spacing: 22 * face.u
                Repeater {
                    model: ["hh", "mm"]
                    Rectangle {
                        required property string modelData
                        width: 300 * face.u; height: 260 * face.u
                        radius: 26 * face.u
                        color: "#1d1c1a"
                        border.color: "#2e2d2a"
                        border.width: Math.max(1, 2 * face.u)
                        Line { anchors.centerIn: parent; text: Qt.formatTime(face.now, parent.modelData); size: 200; color: face.tone; font.family: Theme.display; font.weight: Font.ExtraBold; font.letterSpacing: -8 * face.u }
                        // Where the leaf would turn over.
                        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width; height: Math.max(1, 5 * face.u); color: "black" }
                    }
                }
            }
            Line { anchors.horizontalCenter: parent.horizontalCenter; text: face.day; size: 22 }
        }
    }
    Component {
        id: analog
        Item {
            id: dial
            width: 430 * face.u; height: width
            readonly property real minutes: face.now.getMinutes()
            readonly property real hours: face.now.getHours() % 12 + minutes / 60
            Repeater {
                model: 12
                Rectangle {
                    required property int index
                    readonly property bool quarter: index % 3 === 0
                    width: (quarter ? 9 : 5) * face.u; height: (quarter ? 34 : 18) * face.u
                    radius: width / 2
                    x: (dial.width - width) / 2
                    color: quarter ? face.tone : face.soft
                    antialiasing: true
                    transform: Rotation { origin.x: width / 2; origin.y: dial.height / 2; angle: index * 30 }
                }
            }
            component Hand: Rectangle {
                id: hand
                property real length: 100
                property real angle: 0
                width: 12 * face.u; height: length * face.u
                radius: width / 2
                x: (dial.width - width) / 2
                y: dial.height / 2 - height + width / 2
                antialiasing: true
                transform: Rotation { origin.x: width / 2; origin.y: height - width / 2; angle: hand.angle }
            }
            Hand { length: 122; angle: dial.hours * 30; color: Theme.night.text }
            Hand { length: 178; angle: dial.minutes * 6; color: face.tone }
            Rectangle { anchors.centerIn: parent; width: 24 * face.u; height: width; radius: width / 2; color: face.tone }
        }
    }
    Component {
        id: words
        Column {
            readonly property var told: Fmt.spokenTime(face.now)
            Line { text: parent.told[0]; size: 40 }
            Line { text: parent.told[1]; size: 92; color: face.tone; font.family: Theme.display; font.weight: Font.ExtraBold; font.letterSpacing: -3 * face.u }
            Line { text: parent.told[2]; size: 92; color: Theme.night.text; font.family: Theme.display; font.weight: Font.ExtraBold; font.letterSpacing: -3 * face.u }
        }
    }
    Component {
        id: values
        Column {
            spacing: 24 * face.u
            Line { anchors.horizontalCenter: parent.horizontalCenter; text: Qt.formatTime(face.now, "hh:mm"); size: 128; color: face.tone; font.family: Theme.display; font.weight: Font.ExtraBold; font.letterSpacing: -5 * face.u }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 46 * face.u
                Repeater {
                    model: [
                        { label: Qt.locale().dayName(face.now.getDay(), Locale.LongFormat), value: Qt.formatDate(face.now, "dd.MM.") },
                        { label: Weather.place.name ?? "", value: face.outside },
                        { label: qsTr("Processor"), value: Fmt.temperature(Daemon.snapshot.temp_c) },
                        { label: qsTr("Fan"), value: Fmt.percent(Daemon.snapshot.fan?.percent) }
                    ].filter(v => v.value !== "")
                    Column {
                        required property var modelData
                        spacing: 4 * face.u
                        Line { anchors.horizontalCenter: parent.horizontalCenter; text: parent.modelData.value; size: 38; color: Theme.night.text; font.family: Theme.display; font.weight: Font.Bold }
                        Line { anchors.horizontalCenter: parent.horizontalCenter; text: parent.modelData.label; size: 18 }
                    }
                }
            }
        }
    }
}
