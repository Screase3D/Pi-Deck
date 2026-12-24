import QtQuick
import PiDeck

// Chooses one entry of a long list, typing narrows it down.
Item {
    id: box

    property string title
    property var entries: []
    property string current
    property var callback: null
    property bool shown: false
    signal closed

    function ask(title: string, entries: var, current: string, callback: var): void {
        box.title = title;
        box.entries = entries;
        box.current = current;
        box.callback = callback;
        field.text = "";
        shown = true;
        opacity = 1;
        field.input.forceActiveFocus();
        list.positionViewAtIndex(Math.max(0, entries.indexOf(current)), ListView.Center);
    }
    function close(): void {
        if (!shown)
            return;
        shown = false;
        opacity = 0;
        closed();
    }
    function pick(entry: string): void {
        const run = callback;
        close();
        run(entry);
    }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.8 }
    MouseArea { anchors.fill: parent; enabled: box.shown; onClicked: box.close() }

    Panel {
        anchors.centerIn: parent
        scale: 0.94 + 0.06 * box.opacity
        width: 520
        height: 540
        MouseArea { anchors.fill: parent }
        Heading { id: head; x: 24; y: 20; width: parent.width - 48; text: box.title; font.pixelSize: 22 }
        TextField {
            id: field
            anchors { left: head.left; right: head.right; top: head.bottom; topMargin: 12 }
            placeholder: qsTr("Search")
            onAccepted: if (list.count > 0) box.pick(list.model[0])
        }
        ListView {
            id: list
            anchors { left: head.left; right: head.right; leftMargin: -6; rightMargin: -6; top: field.bottom; topMargin: 10; bottom: cancel.top; bottomMargin: 12 }
            leftMargin: 6
            rightMargin: 6
            topMargin: 6
            bottomMargin: 6
            clip: true
            spacing: 6
            keyNavigationEnabled: false
            model: {
                const wanted = field.text.trim().toLowerCase().replace(/ /g, "_");
                return wanted ? box.entries.filter(e => e.toLowerCase().includes(wanted)) : box.entries;
            }
            delegate: DeckButton {
                required property string modelData
                width: list.width - 12
                height: 46
                text: modelData.replace(/_/g, " ")
                selected: modelData === box.current
                onClicked: box.pick(modelData)
            }
        }
        DeckButton {
            id: cancel
            anchors { right: parent.right; bottom: parent.bottom; margins: 20 }
            text: qsTr("Cancel")
            onClicked: box.close()
        }
    }
}
