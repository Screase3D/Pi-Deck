import QtQuick
import PiDeck

// Colours of the screen, with a picture to judge them by.
Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    onShownChanged: Tint.off = false
    signal openRequested(string id)
    // Where going back leads.
    readonly property string above: "settings"
    readonly property var hints: [
        { key: "← →", label: qsTr("Change") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: Tint.curves && Tint.matrix ? qsTr("Counts for everything on the screen, also for games")
        : Tint.curves ? qsTr("Everywhere, only the saturation just in Pi-Deck")
        : Tint.matrix ? qsTr("Saturation and tint everywhere, the rest only in Pi-Deck")
        : qsTr("Only in Pi-Deck. Other programs need a newer kernel")
    readonly property Item entry: null

    function take(wish: var): void {
        Tint.off = false;
        const all = Object.assign({}, Tint.chosen, wish);
        Prefs.tintSaturation = all.saturation;
        Prefs.tintContrast = all.contrast;
        Prefs.tintBlack = all.black;
        Prefs.tintMid = all.mid;
        Prefs.tintRed = all.red;
        Prefs.tintGreen = all.green;
        Prefs.tintBlue = all.blue;
    }

    component Tuner: SliderRow {
        id: tuner
        required property string part
        property int least: 50
        property int most: 100
        width: parent.width
        implicitHeight: 38
        room: 106
        from: least / most
        step: 1 / most
        value: Tint.chosen[part] / most
        text: (least < 0 && Tint.chosen[part] > 0 ? "+" : "") + Tint.chosen[part]
        onMoved: value => page.take({ [tuner.part]: Math.round(value * most) })
    }

    DeckButton {
        id: back
        x: Theme.margin
        y: 10
        width: 48
        padding: 0
        icon: "back"
        Accessible.name: qsTr("To the settings")
        onClicked: page.openRequested("settings")
    }
    Heading { anchors { left: back.right; leftMargin: 14; verticalCenter: back.verticalCenter } text: qsTr("Colours of the screen"); font.pixelSize: 24 }
    Segmented {
        id: presets
        anchors { right: parent.right; rightMargin: Theme.margin; verticalCenter: back.verticalCenter }
        options: Tint.presets
        current: Tint.preset
        onPicked: value => page.take(Tint.presets.find(p => p.value === value).tint)
    }

    Panel {
        id: main
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68; bottom: parent.bottom; bottomMargin: 10 }
        TestPicture { anchors { fill: parent; margins: 14; bottomMargin: 70 } }
        DeckButton {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 14 }
            text: Tint.off ? qsTr("This is how the screen shows it by itself") : qsTr("Compare with before")
            icon: Tint.off ? "eye-off" : "eye"
            selected: Tint.off
            enabled: Tint.preset !== "plain"
            onClicked: Tint.off = !Tint.off
        }
    }
    Panel {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: main.top; bottom: main.bottom }
        width: 356
        Column {
            id: tuners
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 14; topMargin: 6 }
            Tuner { part: "saturation"; least: 0; most: 200; label: qsTr("Saturation") }
            Tuner { part: "contrast"; least: 0; label: qsTr("Contrast") }
            Tuner { part: "black"; least: 0; most: 25; label: qsTr("Black level") }
            Tuner { part: "mid"; least: -100; label: qsTr("Midtones") }
            Tuner { part: "red"; label: qsTr("Red") }
            Tuner { part: "green"; label: qsTr("Green") }
            Tuner { part: "blue"; label: qsTr("Blue") }
        }
        Column {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 14 }
            visible: Session.simulated || Desk.range.now !== undefined
            spacing: 6
            DeckText { text: qsTr("Levels on the HDMI cable"); font.pixelSize: 15; font.weight: Font.Medium }
            Segmented {
                width: parent.width
                stretch: true
                padding: 4
                options: [
                    { value: "automatic", label: qsTr("Automatic") },
                    { value: "full", label: "0–255" },
                    { value: "limited", label: "16–235" }
                ]
                current: Desk.range.next ?? "automatic"
                onPicked: value => Desk.setRange(value)
            }
            DeckText {
                width: parent.width
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                color: Desk.range.now !== Desk.range.next ? Theme.accent : Theme.quiet
                font.pixelSize: 13
                text: Desk.range.now !== Desk.range.next ? qsTr("Applies the next time you log in or switch on.") : qsTr("If black looks grey, try 0–255. If dark parts drown, try 16–235.")
            }
        }
    }
}
