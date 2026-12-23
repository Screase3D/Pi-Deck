import QtQuick
import PiDeck

// Asks before something that cannot be taken back.
Item {
    id: box

    property string title
    property string text
    property string action
    property var callback: null
    signal closed

    function ask(title: string, text: string, action: string, callback: var): void {
        box.title = title;
        box.text = text;
        box.action = action;
        box.callback = callback;
        visible = true;
        cancel.forceActiveFocus();
    }
    function close(): void {
        visible = false;
        closed();
    }

    visible: false

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.8 }
    MouseArea { anchors.fill: parent; onClicked: box.close() }

    Panel {
        anchors.centerIn: parent
        width: 460
        height: content.height + 48
        MouseArea { anchors.fill: parent }
        Column {
            id: content
            x: 24; y: 24
            width: parent.width - 48
            spacing: 12
            Heading { width: parent.width; text: box.title; font.pixelSize: 22 }
            DeckText {
                width: parent.width
                text: box.text
                color: Theme.quiet
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                lineHeight: 1.2
            }
            Item { width: 1; height: 4 }
            Row {
                spacing: 10
                anchors.right: parent.right
                DeckButton {
                    id: cancel
                    height: 52
                    text: qsTr("Cancel")
                    onClicked: box.close()
                }
                DeckButton {
                    height: 52
                    text: box.action
                    primary: true
                    onClicked: {
                        const run = box.callback;
                        box.close();
                        run();
                    }
                }
            }
        }
    }
}
