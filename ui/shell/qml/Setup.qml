import QtQuick
import PiDeck

// Shown once before the first start.
Rectangle {
    id: setup

    property int step: 0
    readonly property var steps: [
        { id: "hello", label: qsTr("Welcome"), title: qsTr("Hello!"), text: qsTr("A few questions, then the deck is yours. Everything can be changed later.") },
        { id: "region", label: qsTr("Country"), title: qsTr("Where are you?"), text: qsTr("Clock, language, keyboard and Wi-Fi follow. Each can be changed on its own.") },
        { id: "wifi", label: qsTr("Wi-Fi"), title: qsTr("Into the network"), text: Network.kind === "wifi" ? qsTr("Connected with %1.").arg(Network.name) : Network.kind === "ethernet" ? qsTr("Connected with a cable, so this can wait.") : qsTr("Touch your network.") },
        { id: "look", label: qsTr("Look"), title: qsTr("How should it look?"), text: qsTr("There is more under Settings, your own pictures too.") },
        { id: "start", label: qsTr("Start"), title: qsTr("How should it start?"), text: Desk.alone ? qsTr("Pi-Deck is the interface of this deck.") : qsTr("Pi-Deck can take the place of the desktop.") },
        { id: "programs", label: qsTr("Programs"), title: qsTr("What do you want to do?"), text: chosen.length === 0 ? qsTr("Choose what the deck should fetch for you.") : qsTr("They are installed after the setup, while you look around.") },
        { id: "deck", label: qsTr("Hardware"), title: qsTr("What is inside your deck?"), text: qsTr("This is what the system service found.") },
        { id: "done", label: qsTr("Done"), title: qsTr("That is it"), text: qsTr("Everything you change can be undone in the history.") }
    ].filter(s => s.id !== "wifi" || Network.wifiPresent)
    readonly property string now: steps[step].id
    readonly property var machine: Daemon.machine
    // Programs of the catalogue to install when all this is over.
    property var chosen: []
    // Leads to the backups when all this is over.
    property bool restore: false
    // Whether the system is changed to suit a handheld when all this is over.
    property bool fit: Desk.alone
    readonly property var offers: ["chrome", "code", "claude-code", "retroarch", "ppsspp", "moonlight", "libreoffice", "wine"]
        .map(id => Daemon.apps.find(a => a.id === id)).filter(a => a)
    // The program has to start again to speak another language.
    property string spoken
    signal finished
    signal inputRequested(var question, var callback)

    function go(next: int): void {
        if (next >= steps.length) {
            finished();
            return;
        }
        step = Math.max(0, next);
        if (Theme.motion)
            enter.restart();
    }
    function speak(language: string): void {
        Prefs.language = language;
        if (language !== spoken && !Session.simulated)
            Session.restartShell();
    }
    // For the test that looks at every page.
    function show(id: string): void { step = Math.max(0, steps.findIndex(s => s.id === id)); }

    color: Theme.ground

    component Fact: Rectangle {
        property string label
        property string detail
        property bool found: false
        width: (grid.width - 10) / 2
        height: 84
        radius: Theme.radius
        color: Theme.raised
        border.color: found ? Theme.accent : Theme.line
        Column {
            anchors { left: parent.left; leftMargin: 16; right: badge.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
            spacing: 3
            DeckText { width: parent.width; text: parent.parent.label; font.pixelSize: 17; font.weight: Font.DemiBold }
            DeckText { width: parent.width; text: parent.parent.detail; color: Theme.quiet; font.pixelSize: 15 }
        }
        DeckText {
            id: badge
            anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
            text: parent.found ? qsTr("Found") : qsTr("Missing")
            color: parent.found ? Theme.accent : Theme.quiet
            font.pixelSize: 15
            font.weight: Font.DemiBold
        }
    }

    MouseArea { anchors.fill: parent }

    Rectangle {
        id: rail
        width: 264
        height: parent.height
        color: Theme.surface
        clip: true
        // The chosen picture, so that a choice shows at once.
        Backdrop {
            id: scene
            // Wide enough that the picture reaches the ground.
            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom }
            width: 340
            height: 128
            bare: true
            choice: Prefs.background
            cut: 0.6
            Component.onCompleted: stir()
            onChoiceChanged: stir()
            Rectangle {
                width: parent.width
                height: 60
                gradient: Gradient {
                    GradientStop { position: 0; color: Theme.surface }
                    GradientStop { position: 1; color: Qt.rgba(Theme.surface.r, Theme.surface.g, Theme.surface.b, 0) }
                }
            }
        }
        Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: Theme.line }
        DeckText {
            x: 24; y: 30
            textFormat: Text.StyledText
            text: "PI<font color=\"" + Theme.accent + "\">//</font>DECK"
            font.family: Theme.display
            font.weight: Font.ExtraBold
            font.pixelSize: 28
            font.letterSpacing: -1
        }
        Column {
            x: 16; y: 88
            width: parent.width - 32
            spacing: 4
            Repeater {
                model: setup.steps.length
                Rectangle {
                    id: mark
                    required property int index
                    readonly property bool past: index < setup.step
                    readonly property bool here: index === setup.step
                    width: parent.width
                    height: 44
                    radius: Theme.buttonRadius
                    color: here ? Theme.raised : "transparent"
                    Behavior on color { ColorAnimation { duration: Theme.normal } }
                    Rectangle {
                        id: dot
                        anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
                        width: 24; height: 24; radius: 12
                        color: mark.past ? Theme.accent : "transparent"
                        border.color: mark.past || mark.here ? Theme.accent : Theme.line
                        border.width: 2
                        Glyph { anchors.centerIn: parent; visible: mark.past; name: "check"; size: 16; tone: Theme.accentText }
                        DeckText {
                            anchors.centerIn: parent
                            visible: !mark.past
                            text: mark.index + 1
                            color: mark.here ? Theme.accent : Theme.quiet
                            font.family: Theme.display
                            font.weight: Font.Bold
                            font.pixelSize: 13
                        }
                    }
                    DeckText {
                        anchors { left: dot.right; leftMargin: 12; right: parent.right; verticalCenter: parent.verticalCenter }
                        text: setup.steps[mark.index]?.label ?? ""
                        color: mark.here ? Theme.text : Theme.quiet
                        font.weight: Font.DemiBold
                        font.pixelSize: 16
                    }
                    // Back is always possible.
                    Tap { enabled: mark.past; onHit: setup.go(mark.index) }
                }
            }
        }
    }

    Item {
        id: content
        anchors { left: rail.right; leftMargin: 36; right: parent.right; rightMargin: 36; top: parent.top; topMargin: 30; bottom: parent.bottom; bottomMargin: 26 }
        transform: Translate { id: slide }
        ParallelAnimation {
            id: enter
            NumberAnimation { target: content; property: "opacity"; from: 0; to: 1; duration: Theme.normal }
            NumberAnimation { target: slide; property: "x"; from: 24; to: 0; duration: Theme.normal; easing.type: Easing.OutCubic }
        }

        Column {
            id: headline
            width: parent.width
            spacing: 6
            DeckText {
                width: parent.width
                text: setup.steps[setup.step].title
                font.family: Theme.display
                font.weight: Font.ExtraBold
                font.pixelSize: 34
                font.letterSpacing: -1
                fontSizeMode: Text.HorizontalFit
                minimumPixelSize: 24
                Accessible.role: Accessible.Heading
            }
            DeckText {
                width: parent.width
                text: setup.steps[setup.step].text
                wrapMode: Text.Wrap
                color: Theme.quiet
            }
        }

        Column {
            id: hello
            visible: setup.now === "hello"
            anchors { left: parent.left; right: parent.right; top: headline.bottom; topMargin: 32 }
            spacing: 12
            // Both names are written in their own language, for whoever cannot
            // read the rest.
            DeckText { text: "Sprache · Language"; color: Theme.quiet; font.pixelSize: 15 }
            Segmented {
                id: languages
                width: parent.width
                stretch: true
                buttonHeight: 72
                options: [{ value: "de", label: "Deutsch" }, { value: "en", label: "English" }]
                current: Prefs.language !== "system" ? Prefs.language : Qt.locale().name.startsWith("de") ? "de" : "en"
                onPicked: value => setup.speak(value)
            }
            Item { width: 1; height: 8 }
            // After a new start on an empty disk.
            ActionRow {
                width: parent.width
                label: qsTr("There is a backup")
                detail: qsTr("Settings, games and projects of a deck from before")
                action: setup.restore ? qsTr("Comes after the setup") : qsTr("Bring it back")
                onRequested: setup.restore = !setup.restore
            }
        }

        Column {
            visible: setup.now === "region"
            anchors { left: parent.left; right: parent.right; top: headline.bottom; topMargin: 20 }
            spacing: 12
            Row {
                id: countries
                readonly property var close: Qt.locale().name.startsWith("de") ? ["DE", "AT", "CH"] : ["GB", "US", "IE"]
                width: parent.width
                spacing: 8
                Repeater {
                    model: countries.close
                    DeckButton {
                        required property string modelData
                        width: (countries.width - 3 * countries.spacing) / 4
                        height: 54
                        padding: 6
                        fontSize: 15
                        enabled: Daemon.connected && !region.working
                        selected: region.fits(modelData)
                        text: Regions.countryName(modelData)
                        onClicked: region.settle(modelData)
                    }
                }
                DeckButton {
                    objectName: "otherCountry"
                    width: (countries.width - 3 * countries.spacing) / 4
                    height: 54
                    padding: 6
                    fontSize: 15
                    enabled: Daemon.connected && !region.working
                    text: qsTr("Another one")
                    onClicked: region.chooseCountry()
                }
            }
            RegionRows {
                id: region
                width: parent.width
                onPickRequested: (title, entries, current, callback) => setup.pickRequested(title, entries, current, callback)
            }
        }

        WifiList {
            visible: setup.now === "wifi"
            shown: visible
            anchors { left: parent.left; leftMargin: -6; right: parent.right; rightMargin: -6; top: headline.bottom; topMargin: 14; bottom: buttons.top; bottomMargin: 14 }
            onInputRequested: (question, callback) => setup.inputRequested(question, callback)
        }

        Column {
            visible: setup.now === "look"
            anchors { left: parent.left; right: parent.right; top: headline.bottom; topMargin: 22 }
            spacing: 10
            Segmented {
                width: parent.width
                stretch: true
                buttonHeight: 54
                options: [{ value: "dark", label: qsTr("Dark") }, { value: "bright", label: qsTr("Bright") }, { value: "day", label: qsTr("By time of day") }]
                current: Prefs.look
                onPicked: value => Prefs.look = value
            }
            ColourPicker { width: parent.width }
            ListView {
                x: -6
                width: parent.width + 12
                height: 118
                orientation: ListView.Horizontal
                leftMargin: 6
                rightMargin: 6
                spacing: 10
                clip: true
                keyNavigationEnabled: false
                cacheBuffer: 2000
                model: Scenes.all.filter(s => !!s.bright === Theme.bright)
                delegate: PictureTile {
                    required property var modelData
                    y: 8
                    width: 150
                    height: 104
                    source: Scenes.source(modelData.id + "-small.jpg")
                    label: modelData.label
                    selected: modelData.id === Prefs.background
                    onChosen: Prefs.background = modelData.id
                }
            }
            SwitchRow {
                width: parent.width
                label: qsTr("Start screen of Pi-Deck")
                visible: Daemon.connected && (tweak("boot-logo").possible ?? false)
                function tweak(id: string): var { return (Daemon.tweaks.tweaks ?? []).find(t => t.id === id) ?? {}; }
                on: tweak("boot-logo").on ?? false
                onToggled: Daemon.change("tweak", { id: "boot-logo", on: !on })
            }
        }

        Column {
            visible: setup.now === "start"
            anchors { left: parent.left; right: parent.right; top: headline.bottom; topMargin: 26 }
            spacing: 10
            SwitchRow {
                width: parent.width
                visible: !Desk.alone
                height: 64
                label: qsTr("Open Pi-Deck after switching on")
                detail: qsTr("The desktop stays installed. The quick menu leads back to it.")
                on: Prefs.autostart
                onToggled: Prefs.autostart = !Prefs.autostart
            }
            SwitchRow {
                objectName: "setupAutologin"
                width: parent.width
                visible: Desk.alone || Session.simulated
                enabled: Daemon.connected && !!Daemon.host.login_screen && !!Daemon.host.session
                height: 64
                label: qsTr("Start without a password")
                detail: qsTr("Whoever switches the deck on is in. SSH and changes to the system still ask for it.")
                on: Daemon.host.autologin ?? false
                onToggled: Daemon.change("autologin", on ? "" : Session.user)
            }
            ChoiceRow {
                width: parent.width
                height: 64
                label: qsTr("Power button")
                options: [{ value: "ask", label: qsTr("Ask") }, { value: "screen", label: qsTr("Screen off") }, { value: "off", label: qsTr("Switch off") }]
                current: Prefs.powerButton
                onPicked: value => Prefs.powerButton = value
            }
            ChoiceRow {
                width: parent.width
                height: 64
                label: qsTr("Quick menu")
                detail: qsTr("Pull at this edge to open it")
                options: [{ value: "left", label: qsTr("Left") }, { value: "right", label: qsTr("Right") }]
                current: Prefs.edgeSide
                onPicked: value => Prefs.edgeSide = value
            }
        }

        Grid {
            id: programs
            visible: setup.now === "programs"
            anchors { left: parent.left; right: parent.right; top: headline.bottom; topMargin: 22 }
            columns: 2
            spacing: 10
            Repeater {
                model: Math.min(setup.offers.length, 8)
                StartTile {
                    required property int index
                    readonly property var app: setup.offers[index] ?? {}
                    width: (programs.width - programs.spacing) / 2
                    height: 72
                    name: app.name ?? ""
                    about: (Qt.locale().name.startsWith("de") ? app.de : app.en) ?? ""
                    done: app.installed ?? false
                    on: setup.chosen.includes(app.id)
                    onToggled: setup.chosen = on ? setup.chosen.filter(id => id !== app.id) : setup.chosen.concat([app.id])
                }
            }
        }
        DeckText {
            visible: setup.now === "programs" && setup.offers.length === 0
            anchors { left: parent.left; right: parent.right; top: headline.bottom; topMargin: 40 }
            text: qsTr("The system service does not answer.")
            color: Theme.quiet
        }

        Flow {
            id: grid
            visible: setup.now === "deck"
            anchors { left: parent.left; right: parent.right; top: headline.bottom; topMargin: 24 }
            spacing: 10
            Fact { label: qsTr("Board"); found: !!setup.machine.model; detail: (setup.machine.model ?? "").replace(/ Rev.*/, "") || qsTr("The service does not answer") }
            Fact { label: qsTr("Fan"); found: setup.machine.has_fan ?? false; detail: found ? qsTr("Can be controlled") : qsTr("Nothing on the connector") }
            Fact { label: qsTr("NVMe SSD"); found: setup.machine.has_ssd ?? false; detail: Daemon.snapshot.ssd?.model ?? qsTr("Not found") }
            Fact { label: qsTr("Touch screen"); found: Session.touch; detail: Screen.width + " × " + Screen.height }
            Fact { label: qsTr("Power sensor"); found: setup.machine.has_power_sensor ?? false; detail: found ? qsTr("Measures the board") : qsTr("Is raspi-utils installed?") }
            Fact { label: qsTr("Clock control"); found: setup.machine.has_clock_control ?? false; detail: found ? qsTr("Profiles work") : qsTr("Profiles are off") }
            SwitchRow {
                objectName: "setupFit"
                width: grid.width
                label: qsTr("Set the system up for a handheld")
                detail: qsTr("Quicker start and network, more memory for games. Tuning, Optimise shows each switch.")
                on: setup.fit
                onToggled: setup.fit = !setup.fit
            }
        }
        Column {
            visible: setup.now === "done"
            anchors { left: parent.left; right: parent.right; top: headline.bottom; topMargin: 28 }
            spacing: 15
            KeyHint { key: qsTr("Edge"); label: Prefs.edgeSide === "left" ? qsTr("Pull at the left: quick menu, open programs, messages") : qsTr("Pull at the right: quick menu, open programs, messages") }
            KeyHint { visible: Desk.alone || Session.simulated; key: "Super"; label: qsTr("From a program to Pi-Deck and back") }
            KeyHint { visible: Desk.alone || Session.simulated; key: qsTr("Super + Space"); label: qsTr("Finds programs, files, games and settings") }
            KeyHint { key: "Tab"; label: qsTr("Next area") }
            KeyHint { key: qsTr("Arrows"); label: qsTr("Move around") }
            KeyHint { key: "Enter"; label: qsTr("Choose") }
            KeyHint { visible: !Desk.alone; key: "F11"; label: qsTr("Window or full screen") }
        }

        Item {
            id: buttons
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            height: 56
            DeckButton {
                anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                height: parent.height
                padding: 26
                fontSize: 16
                visible: setup.step > 0
                text: qsTr("Back")
                onClicked: setup.go(setup.step - 1)
            }
            DeckButton {
                id: next
                objectName: "setupNext"
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                height: parent.height
                padding: 34
                fontSize: 17
                primary: true
                text: setup.now === "done" ? qsTr("Let's go") : setup.now === "wifi" && Network.kind === "" ? qsTr("Later") : qsTr("Next")
                onClicked: setup.go(setup.step + 1)
            }
        }
    }
    signal pickRequested(string title, var entries, string current, var callback)
    Component.onCompleted: {
        spoken = Prefs.language;
        Daemon.loadHost();
        Daemon.loadTweaks();
        next.forceActiveFocus();
    }
}
