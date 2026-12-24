import QtQuick
import PiDeck

// A few things to choose from, each with an icon.
Item {
    id: box

    property string title
    property string text
    // List of `id`, `label` and optionally `icon`, `detail`, `danger`,
    // `marked`, `heading`, and `extra` with an `icon`, a `label` and the `id`
    // it answers with.
    property var entries: []
    property var callback: null
    property var refused: null
    property bool shown: false
    signal closed

    function ask(title: string, text: string, entries: var, callback: var, refused = null): void {
        box.title = title;
        box.text = text;
        box.entries = entries;
        box.callback = callback;
        box.refused = refused;
        shown = true;
        opacity = 1;
        list.positionViewAtBeginning();
        Qt.callLater(() => { if (box.shown) (list.itemAtIndex(entries.findIndex(e => !e.heading)) ?? cancel).forceActiveFocus(); });
    }
    function finish(): void {
        shown = false;
        opacity = 0;
        closed();
    }
    function close(): void {
        if (!shown)
            return;
        const run = refused;
        finish();
        if (run)
            run();
    }
    function pick(id: var): void {
        const run = callback;
        finish();
        run(id);
    }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.8 }
    MouseArea { anchors.fill: parent; enabled: box.shown; onClicked: box.close() }

    Panel {
        anchors.centerIn: parent
        scale: 0.94 + 0.06 * box.opacity
        width: 480
        height: Math.min(552, list.y + list.contentHeight + 24 + 74)
        MouseArea { anchors.fill: parent }
        Heading { id: head; x: 24; y: 20; width: parent.width - 48; text: box.title; font.pixelSize: 20 }
        DeckText {
            id: words
            anchors { left: head.left; right: head.right; top: head.bottom; topMargin: 6 }
            visible: text !== ""
            text: box.text
            color: Theme.quiet
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            lineHeight: 1.2
        }
        ListView {
            id: list
            anchors { left: head.left; right: head.right; leftMargin: -6; rightMargin: -6; top: words.visible ? words.bottom : head.bottom; topMargin: 8; bottom: cancel.top; bottomMargin: 10 }
            topMargin: 6
            bottomMargin: 6
            clip: true
            spacing: 4
            keyNavigationEnabled: false
            interactive: contentHeight > height
            boundsBehavior: Flickable.StopAtBounds
            cacheBuffer: 2000
            model: box.entries
            delegate: Item {
                id: entry
                required property var modelData
                x: 6
                width: list.width - 12
                height: modelData.heading ? 34 : modelData.detail ? 56 : 48
                activeFocusOnTab: !modelData.heading
                readonly property int radius: Theme.buttonRadius
                Accessible.role: modelData.heading ? Accessible.Heading : Accessible.Button
                Accessible.name: modelData.label
                Accessible.onPressAction: box.pick(modelData.id)
                Keys.onPressed: event => {
                    if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
                        event.accepted = true;
                        box.pick(modelData.id);
                    }
                }
                Rectangle {
                    anchors.fill: parent
                    visible: !entry.modelData.heading
                    radius: Theme.buttonRadius
                    color: Theme.raised
                    border.color: entry.modelData.marked ? Theme.accent : Theme.line
                }
                Glyph {
                    id: glyph
                    anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter }
                    visible: !!entry.modelData.icon
                    name: entry.modelData.icon ?? ""
                    tone: entry.modelData.danger ? Theme.errorText : entry.modelData.marked ? Theme.accent : Theme.text
                    size: 22
                }
                Column {
                    anchors { left: parent.left; leftMargin: entry.modelData.heading ? 2 : entry.modelData.icon ? 50 : 16; right: extra.visible ? extra.left : parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                    spacing: 1
                    DeckText {
                        width: parent.width
                        text: entry.modelData.label
                        color: entry.modelData.heading ? Theme.quiet : entry.modelData.danger ? Theme.errorText : Theme.text
                        font.pixelSize: entry.modelData.heading ? 14 : 16
                        font.weight: entry.modelData.heading ? Font.Medium : Font.DemiBold
                    }
                    DeckText {
                        width: parent.width
                        visible: !!entry.modelData.detail
                        text: entry.modelData.detail ?? ""
                        color: Theme.quiet
                        font.pixelSize: 13
                    }
                }
                Tap {
                    enabled: !entry.modelData.heading
                    onHit: box.pick(entry.modelData.id)
                }
                DeckButton {
                    id: extra
                    anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter }
                    visible: !!entry.modelData.extra
                    width: 44; height: 40
                    padding: 0
                    icon: entry.modelData.extra?.icon ?? "close"
                    color: "transparent"
                    border.width: 0
                    Accessible.name: entry.modelData.extra?.label ?? ""
                    onClicked: box.pick(entry.modelData.extra.id)
                    // Not also the entry below.
                    MouseArea { anchors.fill: parent; z: -1 }
                }
            }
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
