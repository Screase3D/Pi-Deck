import QtQuick
import PiDeck

// The last texts that were copied. Choosing one puts it into the program the
// user came from.
Item {
    id: box

    // The window below, 0 without one.
    property int target: 0
    readonly property string targetName: {
        const window = Desk.windows.find(w => w.id === target);
        return window ? Programs.of(window.program, window.app).name ?? window.app : "";
    }
    property bool shown: false
    // Those that stay come first.
    readonly property var pinned: Prefs.pinnedClips
    readonly property var texts: pinned.concat(Desk.clips.filter(c => !pinned.includes(c)))
    signal closed
    signal copied(string text)

    function open(window: int): void {
        target = window;
        shown = true;
        opacity = 1;
        list.positionViewAtBeginning();
        Qt.callLater(() => { if (box.shown) (list.itemAtIndex(0) ?? cancel).forceActiveFocus(); });
    }
    function finish(): void {
        shown = false;
        opacity = 0;
        closed();
    }
    function close(): void {
        if (!shown)
            return;
        const back = target;
        finish();
        if (back)
            Desk.activate(back);
    }
    function pin(text: string, on: bool): void {
        Prefs.pinnedClips = on ? pinned.concat([text]) : pinned.filter(p => p !== text);
        // The row has moved.
        Qt.callLater(() => (list.itemAtIndex(Math.max(0, texts.indexOf(text))) ?? cancel).forceActiveFocus());
    }
    function drop(text: string): void {
        if (pinned.includes(text))
            Prefs.pinnedClips = pinned.filter(p => p !== text);
        Desk.dropClip(text);
    }
    function pick(text: string): void {
        const window = target, app = Desk.windows.find(w => w.id === window)?.app ?? "";
        finish();
        if (window) {
            Desk.paste(text, window, /foot|konsole|term|kitty|console/i.test(app));
        } else {
            Desk.copy(text);
            copied(text);
        }
    }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.85 }
    MouseArea { anchors.fill: parent; enabled: box.shown; onClicked: box.close() }

    Panel {
        anchors.centerIn: parent
        scale: 0.94 + 0.06 * box.opacity
        width: 640
        height: 528
        MouseArea { anchors.fill: parent }
        Heading { id: head; x: 24; y: 20; width: parent.width - 48; text: qsTr("Clipboard"); font.pixelSize: 22 }
        DeckText {
            id: words
            anchors { left: head.left; right: head.right; top: head.bottom; topMargin: 4 }
            text: box.texts.length === 0 ? "" : box.targetName !== "" ? qsTr("Goes straight into %1").arg(box.targetName) : qsTr("Ready to be pasted after that")
            color: Theme.quiet
        }
        ListView {
            id: list
            anchors { left: head.left; right: head.right; leftMargin: -6; rightMargin: -6; top: words.bottom; topMargin: 8; bottom: cancel.top; bottomMargin: 10 }
            topMargin: 6
            bottomMargin: 6
            clip: true
            spacing: 6
            keyNavigationEnabled: false
            boundsBehavior: Flickable.StopAtBounds
            cacheBuffer: 4000
            model: box.texts
            delegate: Rectangle {
                id: entry
                required property string modelData
                readonly property bool stays: box.pinned.includes(modelData)
                x: 6
                width: list.width - 12
                height: line.implicitHeight + 24
                radius: Theme.buttonRadius
                color: Theme.raised
                border.color: Theme.line
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: line.text
                Accessible.onPressAction: box.pick(modelData)
                Keys.onPressed: event => {
                    if (event.isAutoRepeat)
                        return;
                    if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key)) {
                        event.accepted = true;
                        box.pick(modelData);
                    } else if (event.key === Qt.Key_Delete) {
                        event.accepted = true;
                        box.drop(modelData);
                    } else if (event.key === Qt.Key_F) {
                        event.accepted = true;
                        box.pin(modelData, !stays);
                    }
                }
                DeckText {
                    id: line
                    anchors { left: parent.left; leftMargin: 16; right: keep.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                    // Much of it would only slow the list down.
                    text: entry.modelData.slice(0, 400).trim()
                    textFormat: Text.PlainText
                    wrapMode: Text.WrapAnywhere
                    maximumLineCount: 3
                    font.pixelSize: 15
                }
                Item {
                    anchors { left: parent.left; right: keep.left; top: parent.top; bottom: parent.bottom }
                    Tap { onHit: box.pick(entry.modelData) }
                }
                DeckButton {
                    id: keep
                    anchors { right: drop.left; verticalCenter: parent.verticalCenter }
                    width: 44; height: 40
                    padding: 0
                    color: "transparent"
                    border.width: 0
                    Accessible.name: entry.stays ? qsTr("Do not keep it any longer") : qsTr("Keep this")
                    onClicked: box.pin(entry.modelData, !entry.stays)
                    Glyph { anchors.centerIn: parent; name: "pin"; size: 22; tone: entry.stays ? Theme.accent : Theme.quiet }
                }
                DeckButton {
                    id: drop
                    anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter }
                    width: 44; height: 40
                    padding: 0
                    icon: "close"
                    color: "transparent"
                    border.width: 0
                    Accessible.name: qsTr("Forget this")
                    onClicked: box.drop(entry.modelData)
                }
            }
        }
        DeckText {
            anchors { left: head.left; right: head.right; verticalCenter: list.verticalCenter }
            visible: box.texts.length === 0
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            lineHeight: 1.25
            text: Prefs.clipHistory ? qsTr("Nothing copied yet. Everything you copy in any program shows up here until you log out.") : qsTr("Switched off under Settings, Keyboard, mouse.")
            color: Theme.quiet
        }
        DeckButton {
            anchors { left: parent.left; bottom: parent.bottom; margins: 18 }
            height: 48
            visible: Desk.clips.length > 0
            icon: "trash"
            text: box.pinned.length > 0 ? qsTr("Empty the rest") : qsTr("Empty")
            onClicked: Desk.clearClips()
        }
        DeckButton {
            id: cancel
            anchors { right: parent.right; bottom: parent.bottom; margins: 18 }
            height: 48
            text: qsTr("Cancel")
            onClicked: box.close()
        }
    }
}
