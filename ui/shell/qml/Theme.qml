pragma Singleton
import QtQuick

// The only place with fixed colours and sizes, see docs/design/tokens.json.
QtObject {
    readonly property color ground: "#141413"
    readonly property color surface: "#1E1D1B"
    readonly property color raised: "#2B2A27"
    readonly property color line: "#45423C"
    readonly property color text: "#FAF9F5"
    readonly property color quiet: "#BDB8AB"
    readonly property color empty: "#3A3833"
    readonly property color accentText: "#1A0E07"
    readonly property color accentLight: "#F2C29A"
    readonly property color cool: "#8FB4CE"
    readonly property color neutral: "#8A8578"
    readonly property color error: "#E5432D"
    readonly property color errorText: "#F4A08C"

    readonly property var accents: [
        { value: "ember", label: qsTr("Ember"), color: "#F2603C" },
        { value: "orange", label: qsTr("Orange"), color: "#E8703A" },
        { value: "amber", label: qsTr("Amber"), color: "#F0A03C" }
    ]
    readonly property color accent: (accents.find(a => a.value === accentName) ?? accents[1]).color

    // A calm colour of its own for every program.
    readonly property var tones: ["#35505F", "#6B4030", "#4A5238", "#5B3B45", "#3B4660", "#665230"]
    function tone(name: string): color {
        let sum = 7;
        for (let i = 0; i < name.length; ++i)
            sum = (sum * 33 + name.charCodeAt(i)) % 65521;
        return tones[sum % tones.length];
    }

    readonly property string display: "JetBrains Mono"
    readonly property string body: "Inter"

    readonly property int radius: 10
    readonly property int buttonRadius: 8
    readonly property int margin: 24
    readonly property int inner: 16
    readonly property int gap: 20
    readonly property int buttonGap: 6
    readonly property int touch: 48

    // Durations in milliseconds. Without motion everything happens at once.
    property bool motion: true
    readonly property int quick: motion ? 110 : 0
    readonly property int normal: motion ? 200 : 0
    readonly property int slow: motion ? 340 : 0

    // Set by the window. Painted items need the scale to stay sharp when they
    // are enlarged.
    property string accentName
    property real scale: 1
}
