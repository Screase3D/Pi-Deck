import QtQuick
import PiDeck

// One clock of the search: how hot it got, or why it failed.
Item {
    id: bar

    property int mhz: 2400
    // 0 to 1, how much of the height it takes.
    property real level: 0.5
    property var step: null
    // Being tested right now, `progress` is the share that is done.
    property bool active: false
    property real progress: 0
    readonly property bool passed: step?.verdict === "passed"
    readonly property bool failed: !!step && !passed && !active

    // From cool over light to the accent, the way the meters do it.
    function heat(temp: real): color {
        const mix = (a, b, t) => Qt.rgba(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, 1);
        return temp < 63 ? mix(Theme.cool, Theme.accentLight, Math.max(0, (temp - 54) / 9))
                         : mix(Theme.accentLight, Theme.accent, Math.min(1, (temp - 63) / 12));
    }

    Item {
        id: column
        anchors { left: parent.left; right: parent.right; bottom: name.top; bottomMargin: 6 }
        height: (parent.height - 54) * bar.level
        clip: true

        // Not tried yet: only the outline.
        Rectangle {
            anchors.fill: parent
            radius: 6
            color: "transparent"
            border.color: Theme.line
            border.width: 2
            visible: !bar.passed && !bar.failed
        }
        Rectangle {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            height: bar.active ? parent.height * bar.progress : bar.passed ? parent.height : 0
            radius: 6
            color: bar.active ? Theme.accent : bar.heat(bar.step?.peak_c ?? 0)
            Behavior on height { NumberAnimation { duration: Theme.slow * 2; easing.type: Easing.OutCubic } }
            Behavior on color { ColorAnimation { duration: Theme.slow } }
        }
        Rectangle {
            anchors.fill: parent
            radius: 6
            visible: bar.failed
            color: Theme.raised
            border.color: Theme.error
            border.width: 2
            clip: true
            Repeater {
                model: bar.failed ? Math.ceil((parent.height + parent.width) / 16) : 0
                Rectangle {
                    required property int index
                    width: 5
                    height: bar.height * 1.6
                    x: index * 16 - parent.height * 0.36
                    y: -20
                    rotation: 20
                    transformOrigin: Item.Center
                    antialiasing: true
                    color: Theme.error
                    opacity: 0.8
                }
            }
        }
        SequentialAnimation on opacity {
            running: bar.active && bar.visible && Theme.motion
            loops: Animation.Infinite
            alwaysRunToEnd: true
            NumberAnimation { to: 0.6; duration: 900; easing.type: Easing.InOutSine }
            NumberAnimation { to: 1; duration: 900; easing.type: Easing.InOutSine }
        }
    }
    DeckText {
        anchors { horizontalCenter: parent.horizontalCenter; bottom: column.top; bottomMargin: 6 }
        width: Math.min(implicitWidth, bar.width + 14)
        text: bar.active ? Fmt.percent(bar.progress * 100) : bar.failed ? Fmt.verdict(bar.step.verdict) : bar.passed ? Fmt.temperature(bar.step.peak_c) : ""
        color: bar.failed ? Theme.errorText : Theme.text
        font.pixelSize: 14
        font.weight: Font.DemiBold
    }
    DeckText {
        id: name
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom }
        text: Fmt.number(bar.mhz / 1000, 1)
        color: bar.step || bar.active ? Theme.text : Theme.quiet
        font.family: Theme.display
        font.weight: Font.Bold
        font.pixelSize: 16
    }
}
