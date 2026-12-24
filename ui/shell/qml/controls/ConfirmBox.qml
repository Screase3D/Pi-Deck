import QtQuick
import PiDeck

// Asks before something happens. The keyboard starts at "Cancel", unless
// the action does no harm.
Item {
    id: box

    property string title
    property string text
    property string action
    property var callback: null
    // Called when the box closes without a yes.
    property var refused: null
    // The time that is left, 0 without a limit.
    property int seconds: 0
    signal closed

    function ask(title: string, text: string, action: string, callback: var, harmless = false): void {
        insist(title, text, action, callback, harmless, null, 0);
    }
    // Also tells when the answer was no, or nothing came in time.
    function insist(title: string, text: string, action: string, callback: var, harmless: bool, refused: var, seconds: int): void {
        // The last question is over.
        settle();
        box.title = title;
        box.text = text;
        box.action = action;
        box.callback = callback;
        box.refused = refused;
        box.seconds = seconds;
        shown = true;
        opacity = 1;
        (harmless ? confirm : cancel).forceActiveFocus();
    }
    function settle(): void {
        const run = refused;
        refused = null;
        if (run)
            run();
    }
    function close(): void {
        shown = false;
        settle();
        opacity = 0;
        closed();
    }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }
    property bool shown: false

    Timer {
        running: box.shown && box.seconds > 0
        interval: 1000
        repeat: true
        onTriggered: if (--box.seconds === 0) box.close()
    }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.8 }
    MouseArea { anchors.fill: parent; enabled: box.shown; onClicked: box.close() }

    Panel {
        anchors.centerIn: parent
        scale: 0.94 + 0.06 * box.opacity
        width: 460
        height: content.height + 48
        MouseArea { anchors.fill: parent }
        Column {
            id: content
            x: 24; y: 24
            width: parent.width - 48
            spacing: 12
            Heading { width: parent.width; text: box.title; font.pixelSize: 22; wrapMode: Text.Wrap; maximumLineCount: 3 }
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
                    text: box.seconds > 0 ? qsTr("Cancel (%1)").arg(box.seconds) : qsTr("Cancel")
                    onClicked: box.close()
                }
                DeckButton {
                    id: confirm
                    height: 52
                    text: box.action
                    primary: true
                    onClicked: {
                        const run = box.callback;
                        box.refused = null;
                        box.close();
                        run();
                    }
                }
            }
        }
    }
}
