import QtQuick
import PiDeck

// Emojis and the characters that are on no key. Choosing one puts it into the
// program the user came from. Typing searches, the arrows choose.
Item {
    id: box

    // The window below, 0 without one.
    property int target: 0
    // Or a field of Pi-Deck itself.
    property Item writing: null
    readonly property string targetName: {
        const window = Desk.windows.find(w => w.id === target);
        return window ? Programs.of(window.program, window.app).name ?? window.app : "";
    }
    property bool shown: false
    property string group: "smileys"
    property int at: 0
    readonly property int columns: 12
    property var signs: []
    signal closed
    signal copied(string text)

    readonly property var groups: (Prefs.signs.length > 0 ? [{ id: "last", icon: "clock" }] : []).concat(Signs.groups)
    readonly property var groupNames: ({
        last: qsTr("Last ones"), smileys: qsTr("Smileys"), people: qsTr("People"), nature: qsTr("Animals and nature"), food: qsTr("Food"),
        travel: qsTr("Travel"), activities: qsTr("Activities"), objects: qsTr("Objects"), symbols: qsTr("Symbols"), flags: qsTr("Flags"),
        text: qsTr("Characters")
    })

    function open(window: int, item: Item): void {
        target = window;
        writing = item;
        field.text = "";
        group = groups[0].id;
        look();
        shown = true;
        opacity = 1;
        field.input.forceActiveFocus();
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
        else if (writing)
            writing.forceActiveFocus();
    }
    function look(): void {
        const words = field.text.trim();
        signs = words === "" && group === "last" ? Signs.named(Prefs.signs) : Signs.find(words, group, Prefs.signTone);
        at = 0;
        grid.positionViewAtBeginning();
    }
    function choose(id: string): void {
        field.text = "";
        group = id;
        look();
    }
    function turn(by: int): void {
        const now = groups.findIndex(g => g.id === group);
        choose(groups[(now + by + groups.length) % groups.length].id);
    }
    function pick(sign: string): void {
        if (!sign)
            return;
        const window = target, item = writing, app = Desk.windows.find(w => w.id === window)?.app ?? "";
        Prefs.signs = [sign].concat(Prefs.signs.filter(s => s !== sign)).slice(0, 3 * columns);
        finish();
        if (window) {
            Desk.paste(sign, window, /foot|konsole|term|kitty|console/i.test(app), true);
        } else if (item) {
            item.forceActiveFocus();
            item.insert(item.cursorPosition, sign);
            item.textEdited?.();
        } else {
            Desk.copy(sign);
            copied(sign);
        }
    }

    Keys.onPressed: event => {
        const last = signs.length - 1;
        switch (event.key) {
        case Qt.Key_Right: at = Math.min(last, at + 1); break;
        case Qt.Key_Left: at = Math.max(0, at - 1); break;
        case Qt.Key_Down: at = Math.min(last, at + columns); break;
        case Qt.Key_Up: at = at < columns ? at : at - columns; break;
        case Qt.Key_PageDown: at = Math.min(last, at + 5 * columns); break;
        case Qt.Key_PageUp: at = Math.max(0, at - 5 * columns); break;
        default: return;
        }
        event.accepted = true;
        if (at >= 0)
            grid.positionViewAtIndex(at, GridView.Contain);
    }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.85 }
    MouseArea { anchors.fill: parent; enabled: box.shown; onClicked: box.close() }

    component Sign: Text {
        property string sign
        // Written with letters rather than painted.
        property bool plain: false
        // Qt before 6.9 does not put signs together that have a selector for
        // colour in the middle. The font is only in colour anyway.
        text: sign.includes("\u200d") ? sign.replace(/\ufe0f/g, "") : sign
        color: Theme.text
        font.family: plain ? Theme.body : "Noto Color Emoji"
        font.pixelSize: 28
        textFormat: Text.PlainText
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }

    Panel {
        anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 28 - 14 * (1 - box.opacity) }
        width: box.columns * 58 + 28
        height: 540
        MouseArea { anchors.fill: parent }
        Item {
            id: head
            width: parent.width
            height: 64
            Glyph { id: lens; anchors { left: parent.left; leftMargin: 22; verticalCenter: parent.verticalCenter } name: "search"; tone: Theme.accent; size: 24 }
            TextField {
                id: field
                objectName: "signsField"
                anchors { left: lens.right; right: tone.left; verticalCenter: parent.verticalCenter }
                color: "transparent"
                border.width: 0
                input.font.pixelSize: 19
                // The marked sign shows where the user is, not a frame.
                input.activeFocusOnTab: false
                placeholder: qsTr("Search, for example heart or arrow")
                onEdited: box.look()
                onAccepted: box.pick(box.signs[box.at]?.sign ?? "")
            }
            DeckButton {
                id: tone
                anchors { right: keys.left; rightMargin: 4; verticalCenter: parent.verticalCenter }
                width: 48; height: 48
                padding: 0
                color: "transparent"
                border.width: 0
                activeFocusOnTab: false
                Accessible.name: qsTr("Colour of the skin")
                onClicked: {
                    Prefs.signTone = (Prefs.signTone + 1) % 6;
                    const before = box.at;
                    box.look();
                    box.at = before;
                }
                Sign { anchors.centerIn: parent; sign: ["✋", "✋🏻", "✋🏼", "✋🏽", "✋🏾", "✋🏿"][Prefs.signTone]; font.pixelSize: 24 }
            }
            DeckButton {
                id: keys
                anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                width: Desk.alone ? 48 : 0
                visible: Desk.alone
                padding: 0
                icon: "keyboard"
                color: "transparent"
                border.width: 0
                activeFocusOnTab: false
                Accessible.name: qsTr("Keyboard on the screen")
                onClicked: Desk.keyboard = !Desk.keyboard
            }
        }
        Row {
            id: tabs
            anchors { top: head.bottom; horizontalCenter: parent.horizontalCenter }
            height: 50
            Repeater {
                model: box.groups
                Rectangle {
                    id: tab
                    required property var modelData
                    readonly property bool active: modelData.id === box.group && field.text === ""
                    width: (box.columns * 58) / box.groups.length
                    height: 48
                    radius: Theme.buttonRadius
                    color: active ? Theme.raised : "transparent"
                    border.color: active ? Theme.accent : "transparent"
                    Accessible.role: Accessible.PageTab
                    Accessible.name: box.groupNames[modelData.id]
                    Accessible.selected: active
                    Glyph { anchors.centerIn: parent; visible: !!tab.modelData.icon; name: tab.modelData.icon ?? ""; size: 24; tone: tab.active ? Theme.accent : Theme.quiet }
                    Sign { anchors.centerIn: parent; visible: !tab.modelData.icon; sign: tab.modelData.sign ?? ""; plain: tab.modelData.id === "text"; font.pixelSize: 23; opacity: tab.active ? 1 : 0.65 }
                    Tap { onHit: box.choose(tab.modelData.id) }
                }
            }
        }
        Rectangle { anchors.top: tabs.bottom; width: parent.width; height: 1; color: Theme.line }
        GridView {
            id: grid
            anchors { left: parent.left; leftMargin: 14; right: parent.right; rightMargin: 14; top: tabs.bottom; topMargin: 1; bottom: foot.top }
            topMargin: 6
            bottomMargin: 6
            clip: true
            keyNavigationEnabled: false
            boundsBehavior: Flickable.StopAtBounds
            cellWidth: 58
            cellHeight: 54
            cacheBuffer: 300
            model: box.signs
            delegate: Item {
                id: cell
                required property var modelData
                required property int index
                width: grid.cellWidth
                height: grid.cellHeight
                Accessible.role: Accessible.Button
                Accessible.name: modelData.name
                Accessible.onPressAction: box.pick(modelData.sign)
                Rectangle { anchors { fill: parent; margins: 2 } radius: Theme.buttonRadius; color: Theme.raised; border.color: Theme.accent; visible: cell.index === box.at }
                Sign { anchors.fill: parent; sign: cell.modelData.sign; plain: cell.modelData.text }
                Tap { onHit: box.pick(cell.modelData.sign) }
            }
        }
        DeckText {
            anchors.centerIn: grid
            visible: box.signs.length === 0
            text: qsTr("Nothing has this name")
            color: Theme.quiet
        }
        Item {
            id: foot
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            height: 44
            Rectangle { width: parent.width; height: 1; color: Theme.line }
            DeckText {
                anchors { left: parent.left; leftMargin: 20; right: tips.left; rightMargin: 16; verticalCenter: parent.verticalCenter }
                text: box.signs[box.at]?.name ?? ""
                font.pixelSize: 16
                font.weight: Font.DemiBold
            }
            Row {
                id: tips
                anchors { right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter }
                spacing: 18
                KeyHint { key: "Tab"; label: qsTr("Next group") }
                KeyHint { key: "Enter"; label: box.targetName !== "" ? qsTr("Into %1").arg(box.targetName) : box.writing ? qsTr("Insert") : qsTr("Copy") }
                KeyHint { key: "Esc"; label: qsTr("Close") }
            }
        }
    }
}
