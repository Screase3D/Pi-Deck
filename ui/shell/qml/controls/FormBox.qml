import QtQuick
import PiDeck

// Asks for a few lines of text at once.
Item {
    id: box

    property string title
    property string text
    property string action
    property string problem
    // List of `id`, `label` and optionally `value`, `placeholder`, `secret`
    // and `optional`.
    property var fields: []
    property var callback: null
    property bool shown: false
    signal closed

    function ask(question: var, callback: var): void {
        title = question.title;
        text = question.text ?? "";
        action = question.action ?? qsTr("OK");
        problem = question.problem ?? "";
        fields = question.fields;
        box.callback = callback;
        shown = true;
        opacity = 1;
        const missing = fields.findIndex(f => !f.value && !f.optional);
        lines.itemAt(Math.max(0, missing)).focusField();
    }
    function finish(): void {
        shown = false;
        opacity = 0;
        // Passwords do not stay in memory longer than needed.
        fields = [];
        callback = null;
        closed();
    }
    function close(): void {
        if (shown)
            finish();
    }
    function send(): void {
        const answer = {};
        for (let i = 0; i < lines.count; ++i) {
            const line = lines.itemAt(i);
            if (line.text.trim() === "" && !line.modelData.optional) {
                line.focusField();
                return;
            }
            answer[line.modelData.id] = line.text;
        }
        const run = callback;
        finish();
        run(answer);
    }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.8 }
    MouseArea { anchors.fill: parent; enabled: box.shown }

    Panel {
        anchors.centerIn: parent
        scale: 0.94 + 0.06 * box.opacity
        width: 640
        height: content.height + 44
        Column {
            id: content
            x: 24; y: 22
            width: parent.width - 48
            spacing: 10
            Heading { width: parent.width; text: box.title; font.pixelSize: 22 }
            DeckText {
                width: parent.width
                visible: text !== ""
                text: box.text
                color: Theme.quiet
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                lineHeight: 1.2
            }
            Repeater {
                id: lines
                model: box.fields
                Item {
                    id: line
                    required property var modelData
                    required property int index
                    property alias text: field.text
                    function focusField(): void {
                        field.input.forceActiveFocus();
                        field.input.selectAll();
                    }
                    width: content.width
                    height: 52
                    DeckText {
                        anchors { left: parent.left; right: field.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
                        text: line.modelData.label
                        color: Theme.quiet
                        font.pixelSize: 15
                    }
                    TextField {
                        id: field
                        anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                        width: parent.width - 132
                        placeholder: line.modelData.placeholder ?? ""
                        secret: line.modelData.secret ?? false
                        Component.onCompleted: text = line.modelData.value ?? ""
                        onEdited: box.problem = ""
                        onAccepted: line.index < lines.count - 1 ? lines.itemAt(line.index + 1).focusField() : box.send()
                    }
                }
            }
            DeckText {
                width: parent.width
                height: 20
                text: box.problem
                color: Theme.errorText
                font.pixelSize: 15
            }
            Row {
                spacing: 10
                anchors.right: parent.right
                DeckButton { height: 52; text: qsTr("Cancel"); onClicked: box.close() }
                DeckButton { height: 52; text: box.action; primary: true; onClicked: box.send() }
            }
        }
    }
}
