import QtQuick
import PiDeck

Rectangle {
    id: toast

    property bool bad: false

    function show(text: string, problem: bool): void {
        label.text = text;
        bad = problem;
        opacity = 1;
        timer.restart();
    }

    width: Math.min(label.implicitWidth + 40, parent.width - 48)
    height: label.height + 28
    radius: Theme.radius
    color: Theme.raised
    border.color: bad ? Theme.error : Theme.line
    border.width: bad ? 2 : 1
    opacity: 0
    visible: opacity > 0
    transform: Translate { y: (toast.opacity - 1) * 24 }

    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    DeckText {
        id: label
        anchors.centerIn: parent
        width: Math.min(implicitWidth, toast.parent.width - 88)
        wrapMode: Text.Wrap
        maximumLineCount: 3
        color: toast.bad ? Theme.errorText : Theme.text
        font.weight: Font.Medium
        Accessible.role: Accessible.AlertMessage
        Accessible.name: text
    }
    Timer {
        id: timer
        interval: toast.bad ? 7000 : 3500
        onTriggered: toast.opacity = 0
    }
    TapHandler { onTapped: toast.opacity = 0 }
}
