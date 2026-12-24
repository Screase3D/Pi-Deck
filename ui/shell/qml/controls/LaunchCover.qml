import QtQuick
import PiDeck

// Stays in front from the start of a program until its window is there.
Item {
    id: cover

    property var program: ({})
    property bool shown: false
    signal closed
    signal overdue(string name)

    function show(program: var): void {
        cover.program = program;
        shown = true;
        opacity = 1;
        patience.restart();
        forceActiveFocus();
    }
    function close(): void {
        if (!shown)
            return;
        shown = false;
        opacity = 0;
        patience.stop();
        closed();
    }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }
    Accessible.role: Accessible.AlertMessage
    Accessible.name: qsTr("%1 is starting …").arg(program.name ?? "")

    Timer {
        id: patience
        interval: 20000
        onTriggered: {
            const name = cover.program.name;
            cover.close();
            cover.overdue(name);
        }
    }
    MouseArea { anchors.fill: parent; enabled: cover.shown; onClicked: cover.close() }
    Rectangle { anchors.fill: parent; color: Theme.night.ground }
    Rectangle {
        anchors.fill: parent
        color: Theme.tone(cover.program.name ?? "")
        opacity: 0.55
    }
    Column {
        anchors.centerIn: parent
        spacing: 26
        scale: 0.92 + 0.08 * cover.opacity
        ProgramIcon {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 128; height: 128
            program: cover.program
        }
        DeckText {
            anchors.horizontalCenter: parent.horizontalCenter
            text: cover.program.name ?? ""
            color: Theme.onTone
            font.family: Theme.display
            font.weight: Font.ExtraBold
            font.pixelSize: 34
            font.letterSpacing: -0.5
        }
        // Slashes from the logo, one after the other.
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 6
            Repeater {
                model: 5
                Rectangle {
                    id: slash
                    required property int index
                    width: 7; height: 22
                    radius: 2
                    color: Theme.night.accent
                    opacity: 0.25
                    transform: Matrix4x4 { matrix: Qt.matrix4x4(1, -0.36, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1) }
                    SequentialAnimation on opacity {
                        running: cover.shown && Theme.motion
                        loops: Animation.Infinite
                        PauseAnimation { duration: 110 * slash.index }
                        NumberAnimation { to: 1; duration: 180 }
                        NumberAnimation { to: 0.25; duration: 420 }
                        PauseAnimation { duration: 110 * (6 - slash.index) }
                    }
                }
            }
        }
    }
}
