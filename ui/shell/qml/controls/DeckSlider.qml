import QtQuick
import PiDeck

Item {
    id: slider

    property real from: 0
    property real to: 100
    property real step: 1
    property real value: 0
    readonly property real position: (value - from) / (to - from)
    signal moved(real value)

    implicitHeight: Theme.touch
    activeFocusOnTab: true
    readonly property Item focusTarget: handle
    readonly property bool pressed: area.pressed
    Accessible.role: Accessible.Slider

    function choose(wanted: real): void {
        const next = Math.max(from, Math.min(to, Math.round(wanted / step) * step));
        if (next !== value)
            moved(next);
    }

    Keys.onLeftPressed: choose(value - step)
    Keys.onRightPressed: choose(value + step)

    Rectangle {
        id: track
        anchors { left: parent.left; right: parent.right; leftMargin: 9; rightMargin: 9; verticalCenter: parent.verticalCenter }
        height: 8
        radius: 4
        color: Theme.empty
        Rectangle {
            width: parent.width * slider.position
            height: parent.height
            radius: 4
            color: Theme.accent
        }
        Rectangle {
            id: handle
            x: parent.width * slider.position - width / 2
            anchors.verticalCenter: parent.verticalCenter
            width: 20; height: 20; radius: 10
            color: Theme.accent
            scale: area.pressed ? 1.3 : 1
            Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }
        }
    }
    MouseArea {
        id: area
        anchors.fill: parent
        preventStealing: true
        function follow(x: real): void {
            slider.choose(slider.from + (x - track.x) / track.width * (slider.to - slider.from));
        }
        onPressed: event => {
            slider.forceActiveFocus();
            follow(event.x);
        }
        onPositionChanged: event => follow(event.x)
    }
}
