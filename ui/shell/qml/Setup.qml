import QtQuick
import PiDeck

// Shown once before the first start.
Rectangle {
    id: setup

    property int step: 0
    readonly property var steps: [qsTr("Hardware"), qsTr("Look"), qsTr("Start"), qsTr("Done")]
    readonly property var machine: Daemon.machine
    signal finished

    function go(next: int): void {
        if (next >= steps.length) {
            finished();
            return;
        }
        step = Math.max(0, next);
    }

    color: Theme.ground

    component Fact: Rectangle {
        property string label
        property string detail
        property bool found: false
        width: (grid.width - 10) / 2
        height: 84
        radius: Theme.radius
        color: Theme.raised
        border.color: found ? Theme.accent : Theme.line
        Column {
            anchors { left: parent.left; leftMargin: 16; right: badge.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
            spacing: 3
            DeckText { width: parent.width; text: parent.parent.label; font.pixelSize: 17; font.weight: Font.DemiBold }
            DeckText { width: parent.width; text: parent.parent.detail; color: Theme.quiet; font.pixelSize: 15 }
        }
        DeckText {
            id: badge
            anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
            text: parent.found ? qsTr("Found") : qsTr("Missing")
            color: parent.found ? Theme.accent : Theme.quiet
            font.pixelSize: 15
            font.weight: Font.DemiBold
        }
    }

    MouseArea { anchors.fill: parent }

    Rectangle {
        id: rail
        width: 300
        height: parent.height
        color: Theme.surface
        Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: Theme.line }
        DeckText {
            x: 24; y: 32
            textFormat: Text.StyledText
            text: "PI<font color=\"" + Theme.accent + "\">//</font>DECK"
            font.family: Theme.display
            font.weight: Font.ExtraBold
            font.pixelSize: 30
            font.letterSpacing: -1
        }
        Column {
            x: 24; y: 104
            width: parent.width - 48
            spacing: 8
            Repeater {
                model: setup.steps
                Rectangle {
                    required property string modelData
                    required property int index
                    width: parent.width
                    height: 56
                    radius: Theme.buttonRadius
                    color: index === setup.step ? Theme.raised : "transparent"
                    DeckText {
                        x: 16
                        anchors.verticalCenter: parent.verticalCenter
                        text: (parent.index < setup.step ? "✓  " : "") + parent.modelData
                        color: parent.index === setup.step ? Theme.text : Theme.quiet
                        font.weight: Font.DemiBold
                    }
                }
            }
        }
    }

    Item {
        id: content
        anchors { left: rail.right; leftMargin: 40; right: parent.right; rightMargin: 40; top: parent.top; topMargin: 34; bottom: parent.bottom; bottomMargin: 32 }

        Column {
            id: headline
            width: parent.width
            spacing: 6
            DeckText {
                width: parent.width
                text: [qsTr("What is inside your deck?"), qsTr("How should it look?"), qsTr("How should it start?"), qsTr("That is it")][setup.step]
                font.family: Theme.display
                font.weight: Font.ExtraBold
                font.pixelSize: 34
                font.letterSpacing: -1
                fontSizeMode: Text.HorizontalFit
                minimumPixelSize: 24
            }
            DeckText {
                width: parent.width
                text: [qsTr("This is what the system service found."), qsTr("The colour can be changed at any time."), qsTr("Pi-Deck can take the place of the desktop."), qsTr("Everything you change can be undone in the history.")][setup.step]
                color: Theme.quiet
            }
        }

        Flow {
            id: grid
            visible: setup.step === 0
            anchors { left: parent.left; right: parent.right; top: headline.bottom; topMargin: 24 }
            spacing: 10
            Fact { label: qsTr("Board"); found: !!setup.machine.model; detail: (setup.machine.model ?? "").replace(/ Rev.*/, "") || qsTr("The service does not answer") }
            Fact { label: qsTr("Fan"); found: setup.machine.has_fan ?? false; detail: found ? qsTr("Can be controlled") : qsTr("Nothing on the connector") }
            Fact { label: qsTr("NVMe SSD"); found: setup.machine.has_ssd ?? false; detail: Daemon.snapshot.ssd?.model ?? qsTr("Not found") }
            Fact { label: qsTr("Touch screen"); found: Session.touch; detail: Screen.width + " × " + Screen.height }
            Fact { label: qsTr("Power sensor"); found: setup.machine.has_power_sensor ?? false; detail: found ? qsTr("Measures the board") : qsTr("Is raspi-utils installed?") }
            Fact { label: qsTr("Clock control"); found: setup.machine.has_clock_control ?? false; detail: found ? qsTr("Profiles work") : qsTr("Profiles are off") }
        }
        Column {
            visible: setup.step === 1
            anchors { left: parent.left; right: parent.right; top: headline.bottom; topMargin: 32 }
            spacing: 24
            Segmented {
                id: accentPicker
                width: parent.width
                stretch: true
                buttonHeight: 64
                options: Theme.accents
                current: Prefs.accent
                onPicked: value => Prefs.accent = value
            }
            SlashMeter { width: parent.width; height: 40; bars: 24; value: 0.7 }
        }
        Column {
            visible: setup.step === 2
            anchors { left: parent.left; right: parent.right; top: headline.bottom; topMargin: 32 }
            spacing: 12
            SwitchRow {
                width: parent.width
                height: 64
                label: qsTr("Open Pi-Deck after switching on")
                on: Prefs.autostart
                onToggled: Prefs.autostart = !Prefs.autostart
            }
            DeckText {
                width: parent.width
                text: qsTr("The desktop stays installed. The quick menu leads back to it.")
                wrapMode: Text.Wrap
                color: Theme.quiet
            }
        }
        Column {
            visible: setup.step === 3
            anchors { left: parent.left; right: parent.right; top: headline.bottom; topMargin: 32 }
            spacing: 16
            KeyHint { key: "Tab"; label: qsTr("Next area") }
            KeyHint { key: qsTr("Arrows"); label: qsTr("Move around") }
            KeyHint { key: "Enter"; label: qsTr("Choose") }
            KeyHint { key: "M"; label: qsTr("Quick menu with profile, desktop and switching off") }
            KeyHint { key: "F11"; label: qsTr("Window or full screen") }
        }

        DeckButton {
            anchors { left: parent.left; bottom: parent.bottom }
            height: 58
            padding: 26
            fontSize: 16
            visible: setup.step > 0
            text: qsTr("Back")
            onClicked: setup.go(setup.step - 1)
        }
        DeckButton {
            id: next
            anchors { right: parent.right; bottom: parent.bottom }
            height: 58
            padding: 34
            fontSize: 17
            primary: true
            text: setup.step === setup.steps.length - 1 ? qsTr("Let's go") : qsTr("Next")
            onClicked: setup.go(setup.step + 1)
        }
    }
    Component.onCompleted: next.forceActiveFocus()
}
