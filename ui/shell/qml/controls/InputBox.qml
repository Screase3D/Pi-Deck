import QtQuick
import PiDeck

// Asks for a line of text, for example a password.
Item {
    id: box

    property string title
    property string text
    property string action
    property string problem
    property var check: null
    property var callback: null
    property var refused: null
    property bool shown: false
    readonly property bool secret: field.secret
    signal closed

    // `question` has `title` and optionally `text`, `action`, `value`,
    // `placeholder`, `secret`, `problem`, `check` and `refused`. `check` turns
    // the text into what is wrong with it.
    function ask(question: var, callback: var): void {
        box.title = question.title;
        box.text = question.text ?? "";
        box.action = question.action ?? qsTr("OK");
        box.problem = question.problem ?? "";
        box.check = question.check ?? null;
        box.refused = question.refused ?? null;
        box.callback = callback;
        field.secret = question.secret ?? false;
        field.shownAnyway = false;
        field.placeholder = question.placeholder ?? "";
        field.text = question.value ?? "";
        shown = true;
        opacity = 1;
        field.input.forceActiveFocus();
        field.input.selectAll();
    }
    function finish(): void {
        shown = false;
        opacity = 0;
        // Passwords do not stay in memory longer than needed.
        field.text = "";
        callback = refused = null;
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
    function send(): void {
        const wrong = field.text === "" ? " " : check ? check(field.text) : "";
        problem = wrong.trim();
        if (wrong)
            return;
        const run = callback;
        const answer = field.text;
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
        width: 520
        height: content.height + 48
        Column {
            id: content
            x: 24; y: 24
            width: parent.width - 48
            spacing: 12
            Heading { width: parent.width; text: box.title; font.pixelSize: 22; wrapMode: Text.Wrap; maximumLineCount: 3 }
            DeckText {
                width: parent.width
                visible: text !== ""
                text: box.text
                color: Theme.quiet
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                lineHeight: 1.2
            }
            TextField {
                id: field
                width: parent.width
                onAccepted: box.send()
                onEdited: box.problem = ""
            }
            DeckText {
                width: parent.width
                // Always there, so that the dialog does not jump.
                height: 20
                text: box.problem
                color: Theme.errorText
                font.pixelSize: 15
            }
            Row {
                spacing: 10
                anchors.right: parent.right
                DeckButton { height: 52; text: qsTr("Cancel"); onClicked: box.close() }
                DeckButton { height: 52; text: box.action; primary: true; enabled: field.text !== ""; onClicked: box.send() }
            }
        }
    }
}
