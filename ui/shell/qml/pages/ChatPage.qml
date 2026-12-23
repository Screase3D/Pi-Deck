import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal openRequested(string id)

    readonly property var hints: Chat.state === "ready" ? [
        { key: "Enter", label: qsTr("Send") },
        { key: "Esc", label: qsTr("Back") }
    ] : [
        { key: "Enter", label: qsTr("Choose") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: Chat.state === "ready" ? qsTr("Readings and logs go to Claude") : ""
    readonly property Item entry: Chat.state === "ready" ? input : null
    readonly property bool off: Daemon.assistant.level === "off"
    readonly property bool ready: Chat.state === "ready" && !off

    onShownChanged: if (shown && Chat.state !== "ready") Chat.refresh()

    function send(text: string): void {
        if (!ready || Chat.busy)
            return;
        Chat.send(text);
        input.clear();
    }
    readonly property string activity: {
        switch (Chat.tool) {
        case "": return qsTr("thinking …");
        case "check_health": return qsTr("checks the deck …");
        case "read_logs": return qsTr("reads the logs …");
        case "top_processes": return qsTr("looks at the processes …");
        case "list_updates": return qsTr("looks for updates …");
        case "network": return qsTr("looks at the network …");
        case "wait_for_decision": return qsTr("waits for your answer …");
        }
        return qsTr("looks at the deck …");
    }

    Binding {
        target: Chat
        property: "model"
        value: Prefs.assistantModel
    }

    // Before the first conversation.
    Panel {
        anchors { left: parent.left; right: parent.right; margins: Theme.margin; top: parent.top; topMargin: 68 }
        height: 422
        visible: !page.ready
        Column {
            anchors.centerIn: parent
            width: 620
            spacing: 14
            Heading {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                font.pixelSize: 24
                text: page.off ? qsTr("The assistant is switched off") : Chat.state === "missing" ? qsTr("Claude can help on this deck")
                    : Chat.state === "signed-out" ? qsTr("Nearly there: sign in") : qsTr("Looking …")
            }
            DeckText {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                lineHeight: 1.25
                color: Theme.quiet
                text: page.off ? qsTr("Under \"Findings\" you choose what it may do.")
                    : Chat.state === "missing" ? qsTr("Claude Code comes from Anthropic and needs an account with Claude. It gets no shell here, only the tools of the deck, and asks before every change.")
                    : Chat.state === "signed-out" ? qsTr("Claude Code opens in a terminal and shows how to sign in with your account. Pi-Deck never sees your password.") : ""
            }
            Item { width: 1; height: 4 }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 10
                DeckButton {
                    visible: page.off
                    height: 52
                    primary: true
                    text: qsTr("Show")
                    onClicked: page.openRequested("check")
                }
                DeckButton {
                    visible: !page.off && Chat.state === "missing"
                    height: 52
                    primary: true
                    enabled: Daemon.connected && (Daemon.appStatus.phase ?? "idle") === "idle"
                    text: qsTr("Install Claude Code")
                    onClicked: Daemon.installApp("claude-code")
                }
                DeckButton {
                    visible: !page.off && Chat.state === "signed-out"
                    height: 52
                    primary: true
                    text: qsTr("Sign in")
                    onClicked: Chat.signIn()
                }
                DeckButton {
                    visible: !page.off && (Chat.state === "missing" || Chat.state === "signed-out")
                    height: 52
                    text: qsTr("Look again")
                    onClicked: Chat.refresh()
                }
            }
        }
    }

    ListView {
        id: list
        anchors { left: parent.left; right: parent.right; margins: Theme.margin; top: parent.top; topMargin: 66; bottom: bar.top; bottomMargin: 10 }
        visible: page.ready
        clip: true
        spacing: 10
        keyNavigationEnabled: false
        model: Chat.messages
        // Stays at the end while the answer comes in, unless the user reads
        // further up.
        property bool atEnd: true
        onMovementEnded: atEnd = atYEnd
        onContentHeightChanged: if (atEnd) Qt.callLater(positionViewAtEnd)
        onCountChanged: { atEnd = true; Qt.callLater(positionViewAtEnd); }
        delegate: Bubble {
            required property var modelData
            width: list.width
            who: modelData.who
            text: modelData.text
        }
        footer: Item {
            width: list.width
            height: Chat.busy ? answer.height + 10 : 0
            visible: Chat.busy
            Bubble {
                id: answer
                y: 10
                width: parent.width
                who: "assistant"
                text: Chat.answer
                activity: Chat.answer === "" || Chat.tool !== "" ? page.activity : ""
            }
        }
    }
    Column {
        anchors { horizontalCenter: parent.horizontalCenter; bottom: bar.top; bottomMargin: 60 }
        visible: page.ready && Chat.messages.length === 0
        spacing: 18
        Heading {
            anchors.horizontalCenter: parent.horizontalCenter
            font.pixelSize: 24
            text: qsTr("What can I do for the deck?")
        }
        Grid {
            columns: 2
            spacing: 10
            Repeater {
                model: [
                    qsTr("Check the deck and explain what you find"),
                    qsTr("My game stutters, what can I do?"),
                    qsTr("How does the deck start faster?"),
                    qsTr("How do I play longer with the power bank?")
                ]
                DeckButton {
                    required property string modelData
                    width: 400
                    height: 56
                    text: modelData
                    onClicked: page.send(modelData)
                }
            }
        }
    }

    Item {
        id: bar
        anchors { left: parent.left; right: parent.right; margins: Theme.margin; bottom: parent.bottom; bottomMargin: 12 }
        height: 52
        visible: page.ready
        DeckButton {
            id: fresh
            anchors.left: parent.left
            width: 52; height: 52
            visible: Chat.messages.length > 0
            enabled: !Chat.busy
            text: "+"
            fontSize: 24
            Accessible.name: qsTr("New conversation")
            onClicked: Chat.clear()
        }
        Rectangle {
            id: field
            anchors { left: fresh.visible ? fresh.right : parent.left; leftMargin: fresh.visible ? 8 : 0; right: go.left; rightMargin: 8 }
            height: 52
            radius: Theme.buttonRadius
            color: Theme.surface
            border.color: input.activeFocus ? Theme.accent : Theme.line
            clip: true
            TextInput {
                id: input
                anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
                verticalAlignment: TextInput.AlignVCenter
                color: Theme.text
                selectionColor: Theme.accent
                selectedTextColor: Theme.accentText
                font.family: Theme.body
                font.pixelSize: 16
                maximumLength: 2000
                activeFocusOnTab: true
                readonly property Item focusTarget: field
                Accessible.name: qsTr("Your question")
                onAccepted: page.send(text)
                Keys.onPressed: event => {
                    if (event.key !== Qt.Key_PageUp && event.key !== Qt.Key_PageDown)
                        return;
                    event.accepted = true;
                    list.atEnd = false;
                    list.flick(0, event.key === Qt.Key_PageUp ? 1400 : -1400);
                }
            }
            DeckText {
                anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter }
                visible: input.text === "" && !input.preeditText
                text: qsTr("Ask something about the deck")
                color: Theme.quiet
            }
        }
        DeckButton {
            id: go
            anchors.right: parent.right
            height: 52
            primary: !Chat.busy
            enabled: Chat.busy || input.text.trim() !== ""
            text: Chat.busy ? qsTr("Stop") : qsTr("Send")
            onClicked: Chat.busy ? Chat.stop() : page.send(input.text)
        }
    }
}
