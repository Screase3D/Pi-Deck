import QtQuick 2.15

// Login screen for SDDM. It only knows QtQuick and what SDDM hands over:
// sddm, userModel, sessionModel, keyboard and config. If something in here
// does not load, SDDM falls back to its own plain screen.
Rectangle {
    id: root

    width: 1024
    height: 600
    color: "#141413"

    readonly property bool german: Qt.locale().name.indexOf("de") === 0
    function say(english, deutsch) { return german ? deutsch : english; }

    property int user: Math.max(0, userModel.lastIndex)
    property int session: Math.max(0, sessionModel.lastIndex)
    property bool busy: false
    // Our keyboard is there. Asking the keyboard itself would show it for a
    // moment at the start.
    property bool keys: false
    property string message

    function login() {
        if (busy || !users.itemAt(user))
            return;
        busy = true;
        message = "";
        sddm.login(users.itemAt(user).login, password.text, session);
    }

    Connections {
        target: sddm
        function onLoginFailed() {
            root.busy = false;
            root.message = root.say("That was not the right password", "Das war nicht das richtige Passwort");
            password.text = "";
            password.forceActiveFocus();
            shake.restart();
        }
        function onInformationMessage(message) { root.message = message; }
    }

    // The models of SDDM only give their names to a view.
    Repeater {
        id: users
        model: userModel
        Item {
            readonly property string login: model.name
            readonly property string title: model.realName || model.name
        }
    }
    Repeater {
        id: sessions
        model: sessionModel
        Item { readonly property string title: model.name }
    }

    FontLoader { source: "fonts/Inter-Medium.ttf" }
    FontLoader { source: "fonts/Inter-SemiBold.ttf" }
    FontLoader { source: "fonts/JetBrainsMono-Bold.ttf" }
    FontLoader { source: "fonts/JetBrainsMono-ExtraBold.ttf" }

    Image {
        anchors.fill: parent
        source: config.background || "background.jpg"
        fillMode: Image.PreserveAspectCrop
    }
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: "#F0141413" }
            GradientStop { position: 0.55; color: "#00141413" }
        }
    }
    MouseArea { anchors.fill: parent; onClicked: choices.visible = false }

    // Laid out for the screen of the deck, larger on others.
    Item {
        id: stage
        width: 1024
        height: 600
        anchors.centerIn: parent
        scale: Math.min(root.width / width, root.height / height)

        Text {
            x: 48; y: 34
            text: "PI<font color=\"#E8703A\">//</font>DECK"
            textFormat: Text.StyledText
            color: "#FAF9F5"
            font { family: "JetBrains Mono"; pixelSize: 24; weight: Font.ExtraBold }
        }

        Column {
            id: form
            objectName: "form"
            x: 48
            y: root.keys ? 84 : 128
            width: 392
            spacing: 14
            Behavior on y { enabled: root.settled; NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }

            Column {
                visible: !root.keys
                Text {
                    id: clock
                    color: "#FAF9F5"
                    font { family: "JetBrains Mono"; pixelSize: 92; weight: Font.ExtraBold }
                }
                Text {
                    id: date
                    color: "#BDB8AB"
                    font { family: "Inter"; pixelSize: 18; weight: Font.Medium }
                }
            }
            Timer {
                interval: 1000
                running: true
                repeat: true
                triggeredOnStart: true
                onTriggered: {
                    const now = new Date();
                    clock.text = Qt.formatTime(now, "hh:mm");
                    date.text = now.toLocaleDateString(Qt.locale(), root.say("dddd, MMMM d", "dddd, d. MMMM"));
                }
            }
            Item { width: 1; height: root.keys ? 1 : 6 }
            Row {
                spacing: 10
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: users.count > 0 && users.itemAt(root.user) ? users.itemAt(root.user).title : ""
                    color: "#FAF9F5"
                    font { family: "Inter"; pixelSize: 22; weight: Font.DemiBold }
                }
                Key {
                    objectName: "nextUser"
                    visible: users.count > 1
                    width: 150
                    height: 40
                    text: root.say("Somebody else", "Jemand anders")
                    onUsed: root.user = (root.user + 1) % users.count
                }
            }
            Row {
                spacing: 8
                Rectangle {
                    id: field
                    width: 280
                    height: 52
                    radius: 8
                    color: "#1E1D1B"
                    border.color: password.activeFocus ? "#E8703A" : "#45423C"
                    border.width: password.activeFocus ? 2 : 1
                    transform: Translate { id: move }
                    SequentialAnimation {
                        id: shake
                        loops: 2
                        NumberAnimation { target: move; property: "x"; to: 9; duration: 50 }
                        NumberAnimation { target: move; property: "x"; to: -9; duration: 80 }
                        NumberAnimation { target: move; property: "x"; to: 0; duration: 50 }
                    }
                    TextInput {
                        id: password
                        objectName: "password"
                        anchors { left: parent.left; right: show.left; leftMargin: 16; verticalCenter: parent.verticalCenter }
                        // Otherwise SDDM brings up the keyboard of Qt right
                        // away. There is one of our own, for who wants it.
                        activeFocusOnPress: false
                        echoMode: show.on ? TextInput.Normal : TextInput.Password
                        passwordCharacter: "•"
                        clip: true
                        focus: true
                        enabled: !root.busy
                        color: "#FAF9F5"
                        selectionColor: "#E8703A"
                        font { family: "Inter"; pixelSize: 19; weight: Font.Medium }
                        Accessible.name: placeholder.text
                        KeyNavigation.tab: enter
                        Keys.onReturnPressed: root.login()
                        Keys.onEnterPressed: root.login()
                    }
                    MouseArea { anchors.fill: password; anchors.margins: -14; onClicked: password.forceActiveFocus() }
                    Text {
                        id: placeholder
                        anchors { left: password.left; verticalCenter: parent.verticalCenter }
                        visible: password.text === ""
                        text: root.say("Password", "Passwort")
                        color: "#8A8578"
                        font { family: "Inter"; pixelSize: 17; weight: Font.Medium }
                    }
                    Item {
                        id: show
                        property bool on: false
                        anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                        width: 48; height: 48
                        Image { anchors.centerIn: parent; source: show.on ? "icons/eye-off.svg" : "icons/eye.svg"; sourceSize: Qt.size(22, 22); opacity: 0.7 }
                        MouseArea { anchors.fill: parent; onClicked: { show.on = !show.on; password.forceActiveFocus(); } }
                    }
                }
                Key {
                    id: enter
                    objectName: "enter"
                    width: 52; height: 52
                    icon: "forward"
                    label: root.say("Log in", "Anmelden")
                    strong: true
                    enabled: !root.busy
                    KeyNavigation.tab: other
                    onUsed: root.login()
                }
                Key {
                    objectName: "keys"
                    width: 52; height: 52
                    icon: "keyboard"
                    label: root.say("Keyboard on the screen", "Bildschirmtastatur")
                    on: root.keys
                    onUsed: { root.keys = !root.keys; password.forceActiveFocus(); }
                }
            }
            Text {
                objectName: "message"
                width: parent.width
                wrapMode: Text.Wrap
                text: root.busy ? root.say("Logging in …", "Meldet an …") : root.message !== "" ? root.message
                    : keyboard.capsLock ? root.say("Caps lock is on", "Feststelltaste ist an") : ""
                color: root.message !== "" && !root.busy ? "#F4A08C" : "#BDB8AB"
                font { family: "Inter"; pixelSize: 15; weight: Font.Medium }
            }
        }

        // What starts after the password.
        Key {
            id: other
            objectName: "session"
            visible: !root.keys
            x: 48; y: 528
            width: 280
            text: sessions.count > 0 && sessions.itemAt(root.session) ? sessions.itemAt(root.session).title : ""
            label: root.say("Interface: ", "Oberfläche: ") + text
            KeyNavigation.tab: password
            onUsed: choices.visible = !choices.visible
        }
        Rectangle {
            id: choices
            visible: false
            x: 48
            anchors { bottom: other.top; bottomMargin: 8 }
            width: 280
            height: Math.min(340, list.contentHeight + 12)
            radius: 10
            color: "#1E1D1B"
            border.color: "#45423C"
            ListView {
                id: list
                anchors { fill: parent; margins: 6 }
                clip: true
                spacing: 4
                boundsBehavior: Flickable.StopAtBounds
                model: sessionModel
                delegate: Key {
                    width: list.width
                    text: model.name
                    on: index === root.session
                    onUsed: {
                        root.session = index;
                        choices.visible = false;
                        password.forceActiveFocus();
                    }
                }
            }
        }

        Row {
            visible: !root.keys
            anchors { right: parent.right; rightMargin: 48; bottom: parent.bottom; bottomMargin: 24 }
            spacing: 8
            Key { visible: sddm.canSuspend; icon: "moon"; label: root.say("Sleep", "Schlafen"); onUsed: sddm.suspend() }
            Key { objectName: "restart"; visible: sddm.canReboot; icon: "restart"; label: root.say("Restart", "Neu starten"); onUsed: sddm.reboot() }
            Key { objectName: "off"; visible: sddm.canPowerOff; icon: "power"; label: root.say("Switch off", "Ausschalten"); onUsed: sddm.powerOff() }
        }

        KeyPad {
            id: pad
            objectName: "pad"
            visible: root.keys
            width: parent.width
            anchors.bottom: parent.bottom
            german: root.german
            onTyped: function(text) { password.insert(password.cursorPosition, text); }
            onErased: password.remove(password.cursorPosition - 1, password.cursorPosition)
            onFinished: root.login()
        }
    }

    // Nothing glides while everything is still finding its place.
    property bool settled: false
    Timer { interval: 500; running: true; onTriggered: root.settled = true }
    Component.onCompleted: password.forceActiveFocus()
}
