pragma Singleton
import QtQuick

// The only place with fixed colours and sizes, see docs/design/tokens.json.
QtObject {
    id: theme

    // Set by the window.
    property bool bright: false

    component Palette: QtObject {
        property color ground
        property color surface
        property color raised
        property color line
        property color text
        property color quiet
        property color empty
        property color accent
        property color accentText
        property color accentLight
        property color cool
        property color neutral
        property color error
        property color errorText
    }
    readonly property Palette night: Palette {
        ground: "#141413"
        surface: "#1E1D1B"
        raised: "#2B2A27"
        line: "#45423C"
        text: "#FAF9F5"
        quiet: "#BDB8AB"
        empty: "#3A3833"
        accent: theme.chosen.color
        accentText: "#1A0E07"
        accentLight: "#F2C29A"
        cool: "#8FB4CE"
        neutral: "#8A8578"
        error: "#E5432D"
        errorText: "#F4A08C"
    }
    // Paper instead of coal. The colours are deeper, so that they stand out as
    // much as at night.
    readonly property Palette day: Palette {
        ground: "#F3EFE7"
        surface: "#FCFAF6"
        raised: "#E9E3D8"
        line: "#CCC4B5"
        text: "#1F1C18"
        quiet: "#5E584D"
        empty: "#DAD3C5"
        accent: theme.chosen.day
        accentText: "#FFFFFF"
        accentLight: "#B8691F"
        cool: "#33708F"
        neutral: "#857E70"
        error: "#C22A16"
        errorText: "#A3230F"
    }
    readonly property Palette now: bright ? day : night

    readonly property color ground: now.ground
    readonly property color surface: now.surface
    readonly property color raised: now.raised
    readonly property color line: now.line
    readonly property color text: now.text
    readonly property color quiet: now.quiet
    readonly property color empty: now.empty
    readonly property color accent: now.accent
    readonly property color accentText: now.accentText
    readonly property color accentLight: now.accentLight
    readonly property color cool: now.cool
    readonly property color neutral: now.neutral
    readonly property color error: now.error
    readonly property color errorText: now.errorText

    readonly property var colours: [
        { value: "ember", label: qsTr("Ember"), color: "#F2603C", day: "#C93E1E" },
        { value: "orange", label: qsTr("Orange"), color: "#E8703A", day: "#C5500F" },
        { value: "amber", label: qsTr("Amber"), color: "#F0A03C", day: "#96610A" },
        { value: "moss", label: qsTr("Moss"), color: "#8DBB6A", day: "#4A7729" },
        { value: "teal", label: qsTr("Teal"), color: "#4DBDAB", day: "#1C766A" },
        { value: "sky", label: qsTr("Sky"), color: "#6DB1EC", day: "#1D6CAE" },
        { value: "violet", label: qsTr("Violet"), color: "#AE97F5", day: "#6A4DC2" },
        { value: "rose", label: qsTr("Rose"), color: "#EC84AC", day: "#B4366D" }
    ]
    readonly property var chosen: colours.find(a => a.value === accentName) ?? colours[1]
    // For a choice, in the colours of now.
    readonly property var accents: colours.map(c => ({ value: c.value, label: c.label, color: bright ? c.day : c.color }))

    // A calm colour of its own for every program.
    // They are dark by day as well, with bright letters on them.
    readonly property color onTone: night.text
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
