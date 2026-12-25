import QtQuick
import PiDeck

// A timer is over or the alarm rings.
Item {
    id: box

    readonly property bool wanted: Timers.ringing.kind !== undefined
    property bool shown: false
    // Kept while it fades out.
    property var ring: ({})
    signal closed

    onWantedChanged: wanted ? show(Timers.ringing) : hide()
    function show(what: var): void {
        ring = what;
        shown = true;
        opacity = 1;
        done.forceActiveFocus();
    }
    function hide(): void {
        if (!shown)
            return;
        shown = false;
        opacity = 0;
        closed();
    }
    function close(): void {
        Timers.hush();
        hide();
    }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.92 }
    MouseArea { anchors.fill: parent }

    Column {
        anchors.centerIn: parent
        spacing: 18
        Glyph {
            anchors.horizontalCenter: parent.horizontalCenter
            name: box.ring.kind === "alarm" ? "alarm" : "timer"
            size: 110
            tone: Theme.accent
            SequentialAnimation on rotation {
                running: box.shown && Theme.motion
                loops: Animation.Infinite
                alwaysRunToEnd: true
                NumberAnimation { from: 0; to: 9; duration: 70 }
                NumberAnimation { to: -9; duration: 140 }
                NumberAnimation { to: 7; duration: 130 }
                NumberAnimation { to: 0; duration: 100 }
                PauseAnimation { duration: 900 }
            }
        }
        DeckText {
            anchors.horizontalCenter: parent.horizontalCenter
            text: box.ring.kind === "alarm" ? box.ring.label : box.ring.label || qsTr("Time is up")
            font.family: Theme.display
            font.weight: Font.ExtraBold
            font.pixelSize: 44
            Accessible.role: Accessible.Heading
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 12
            DeckButton { height: 64; padding: 30; fontSize: 18; text: qsTr("%1 more minutes").arg(box.ring.kind === "alarm" ? 10 : 5); onClicked: Timers.hush(box.ring.kind === "alarm" ? 10 : 5) }
            DeckButton { id: done; height: 64; padding: 46; fontSize: 19; primary: true; text: qsTr("Done"); onClicked: Timers.hush() }
        }
    }
}
