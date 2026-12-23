import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal setupRequested
    readonly property var hints: [
        { key: "Enter", label: qsTr("Choose") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: "github.com/Screase3D/Pi-Deck"

    Panel {
        id: main
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68 }
        height: 422
        Column {
            x: 16; y: 14
            width: parent.width - 32
            spacing: 10
            Heading { text: qsTr("Look"); height: 28 }
            Segmented {
                width: parent.width
                stretch: true
                options: Theme.accents
                current: Prefs.accent
                onPicked: value => Prefs.accent = value
            }
            SlashMeter { width: parent.width; height: 26; bars: 40; value: page.shown ? 0.72 : 0.1 }
            Item { width: 1; height: 2 }
            Heading { text: qsTr("Behaviour"); height: 28 }
            SwitchRow {
                width: parent.width
                height: 52
                label: qsTr("Animations")
                on: Prefs.motion
                onToggled: Prefs.motion = !Prefs.motion
            }
            SwitchRow {
                width: parent.width
                height: 52
                label: qsTr("Open Pi-Deck after switching on")
                on: Prefs.autostart
                onToggled: Prefs.autostart = !Prefs.autostart
            }
            SwitchRow {
                width: parent.width
                height: 52
                label: qsTr("Show the frame rate")
                on: Prefs.frameRate
                onToggled: Prefs.frameRate = !Prefs.frameRate
            }
        }
    }
    Panel {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: main.top }
        width: 316
        height: 422
        Column {
            x: 16; y: 14
            width: parent.width - 32
            Heading { text: qsTr("About"); height: 32 }
            ValueRow { width: parent.width; label: qsTr("Pi-Deck"); value: Session.version }
            ValueRow { width: parent.width; label: qsTr("Board"); value: (Daemon.machine.model ?? "").replace(/^Raspberry /, "").replace(/ Rev.*| Model.*/, "") || Fmt.none }
            ValueRow { width: parent.width; label: qsTr("Kernel"); value: (Daemon.machine.kernel ?? "").split("+")[0] || Fmt.none }
            ValueRow { width: parent.width; label: qsTr("Fonts"); value: "OFL" }
        }
        DeckText {
            anchors { left: parent.left; right: parent.right; bottom: again.top; margins: 16 }
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            color: Theme.quiet
            font.pixelSize: 15
            lineHeight: 1.2
            text: qsTr("With animations off, everything happens at once. That saves a little power and helps if movement makes you uncomfortable.")
        }
        DeckButton {
            id: again
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
            height: 52
            text: qsTr("Show the setup again")
            onClicked: page.setupRequested()
        }
    }
}
