import QtQuick
import PiDeck

// One part of a conversation. The user is on the right.
Item {
    id: bubble

    property string who
    property string text
    // What the assistant does at the moment.
    property string activity
    readonly property bool own: who === "user"
    readonly property bool bad: who === "error"

    height: box.height

    Rectangle {
        id: box
        x: bubble.own ? parent.width - width : 0
        width: Math.min(Math.max(label.implicitWidth, busy.visible ? busy.implicitWidth : 0) + 32, parent.width * 0.86)
        height: content.height + 22
        radius: Theme.radius
        color: bubble.own ? Theme.raised : bubble.bad ? "transparent" : Theme.surface
        border.color: bubble.bad ? Theme.error : Theme.line
        Column {
            id: content
            x: 16; y: 11
            width: parent.width - 32
            spacing: 6
            DeckText {
                id: label
                width: parent.width
                visible: text !== ""
                text: bubble.text
                // The answer has been freed of pictures before, see chat.cpp.
                textFormat: bubble.who === "assistant" ? Text.MarkdownText : Text.PlainText
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                lineHeight: 1.2
                color: bubble.bad ? Theme.errorText : Theme.text
                linkColor: Theme.accent
            }
            DeckText {
                id: busy
                visible: text !== ""
                text: bubble.activity
                color: Theme.quiet
                font.pixelSize: 14
                SequentialAnimation on opacity {
                    running: busy.visible && Theme.motion
                    loops: Animation.Infinite
                    NumberAnimation { to: 0.45; duration: 700; easing.type: Easing.InOutQuad }
                    NumberAnimation { to: 1; duration: 700; easing.type: Easing.InOutQuad }
                }
            }
        }
    }
}
