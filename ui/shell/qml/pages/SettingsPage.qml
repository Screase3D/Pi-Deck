import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal setupRequested
    signal keysRequested
    signal placeRequested
    // Whose buttons, see ControllerMaps, and the title.
    signal controllerRequested(string subject, string title)
    signal openRequested(string id)
    signal inputRequested(var question, var callback)
    signal pickRequested(string title, var entries, string current, var callback)
    signal pictureRequested(var callback)
    signal noticeRequested(string text)
    signal menuRequested(string title, string text, var entries, var callback, var refused)
    signal confirmRequested(string title, string text, string action, var callback)
    signal lockRequested(var callback)
    signal trialRequested(string title, string text, string action, var callback, var refused)
    readonly property var hints: [
        { key: "Enter", label: qsTr("Choose") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: "github.com/Screase3D/Pi-Deck"
    readonly property Item entry: groupItems.itemAtIndex(Math.max(0, groups.findIndex(g => g.id === group)))
    // The window marks the area at the edge.
    readonly property bool showsEdge: shown && group === "edge"

    property string group: "look"
    readonly property var groups: [
        { id: "look", icon: "palette", label: qsTr("Look"), content: look },
        { id: "start", icon: "home", label: qsTr("Start page"), content: start },
        { id: "display", icon: "display", label: qsTr("Display"), content: display },
        { id: "sound", icon: "sound", label: qsTr("Sound"), content: sound },
        { id: "bluetooth", icon: "bluetooth", label: qsTr("Bluetooth"), content: bluetooth }
    ].concat(Desk.alone || Session.simulated ? [{ id: "input", icon: "keyboard", label: qsTr("Keyboard, mouse"), content: input }] : []).concat([
        { id: "games", icon: "game", label: qsTr("Games"), content: games },
        { id: "controller", icon: "joystick", label: qsTr("Controller"), content: controller },
        { id: "control", icon: "touch", label: qsTr("Controls"), content: control },
        { id: "edge", icon: "power", label: qsTr("Edge and button"), content: edge },
        { id: "tiles", icon: "more", label: qsTr("Quick menu"), content: tiles },
        { id: "programs", icon: "grid", label: qsTr("Programs"), content: programs },
        { id: "messages", icon: "bell", label: qsTr("Messages"), content: messages },
        { id: "warnings", icon: "warning", label: qsTr("Warnings"), content: warnings },
        { id: "assistant", icon: "assistant", label: qsTr("Assistant"), content: assistant },
        { id: "backup", icon: "archive", label: qsTr("Backup"), content: backup },
        { id: "deck", icon: "deck", label: qsTr("Deck"), content: deck },
        { id: "system", icon: "refresh", label: "Pi-Deck", content: system },
        { id: "about", icon: "info", label: qsTr("About"), content: about }
    ])
    readonly property var config: Daemon.settings.config ?? ({})
    // The program has to start again to speak another language.
    property string spoken
    Component.onCompleted: spoken = Prefs.language

    ListView {
        id: groupItems
        anchors { left: parent.left; leftMargin: Theme.margin - 6; top: parent.top; topMargin: 8; bottom: parent.bottom }
        width: 212
        leftMargin: 6
        rightMargin: 6
        topMargin: 6
        bottomMargin: 12
        clip: true
        spacing: 6
        keyNavigationEnabled: false
        cacheBuffer: 2000
        boundsBehavior: Flickable.StopAtBounds
        model: page.groups
        delegate: Rectangle {
            id: groupItem
            required property var modelData
            readonly property bool selected: modelData.id === page.group
            // Also when somebody else has chosen it.
            onSelectedChanged: if (selected) ListView.view.positionViewAtIndex(index, ListView.Contain)
            required property int index
            width: 200
            height: 46
            radius: Theme.buttonRadius
            color: selected ? Theme.accent : "transparent"
            Behavior on color { ColorAnimation { duration: Theme.quick } }
            activeFocusOnTab: true
            Accessible.role: Accessible.PageTab
            Accessible.name: modelData.label
            Accessible.selected: selected
            function choose(): void {
                if (selected)
                    return;
                page.group = modelData.id;
                scroll.contentY = 0;
                if (Theme.motion)
                    enter.restart();
            }
            Keys.onPressed: event => {
                if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
                    event.accepted = true;
                    choose();
                }
            }
            Glyph {
                id: groupIcon
                anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
                size: 22
                name: groupItem.modelData.icon
                tone: groupItem.selected ? Theme.accentText : Theme.quiet
            }
            DeckText {
                anchors { left: groupIcon.right; leftMargin: 12; right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                text: groupItem.modelData.label
                color: groupItem.selected ? Theme.accentText : Theme.text
                font.pixelSize: 15
                font.weight: Font.DemiBold
            }
            Tap {
                onHit: {
                    groupItem.forceActiveFocus();
                    groupItem.choose();
                }
            }
        }
    }
    Flickable {
        id: scroll
        anchors { left: groupItems.right; leftMargin: 8; right: parent.right; rightMargin: Theme.margin - 6; top: parent.top; topMargin: 8; bottom: parent.bottom }
        contentWidth: width
        contentHeight: content.height + 18
        clip: true
        interactive: contentHeight > height
        boundsBehavior: Flickable.StopAtBounds
        Loader {
            id: content
            x: 6
            y: 6
            width: scroll.width - 12
            sourceComponent: page.groups.find(g => g.id === page.group).content
            transform: Translate { id: slide }
            ParallelAnimation {
                id: enter
                NumberAnimation { target: content; property: "opacity"; from: 0; to: 1; duration: Theme.normal }
                NumberAnimation { target: slide; property: "y"; from: 14; to: 0; duration: Theme.normal; easing.type: Easing.OutCubic }
            }
        }
    }

    Component {
        id: look
        Column {
            spacing: 8
            ChoiceRow {
                width: parent.width
                label: qsTr("Look")
                detail: Prefs.look === "day" ? qsTr("Bright from 7:00 to 19:00") : ""
                options: [
                    { value: "dark", label: qsTr("Dark") },
                    { value: "bright", label: qsTr("Bright") },
                    { value: "day", label: qsTr("By time of day") }
                ]
                current: Prefs.look
                onPicked: value => Prefs.look = value
            }
            Rectangle {
                width: parent.width
                height: 62
                radius: Theme.buttonRadius
                color: Theme.surface
                border.color: Theme.line
                DeckText {
                    anchors { left: parent.left; leftMargin: 14; right: colours.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
                    text: qsTr("Colour")
                    font.pixelSize: 15
                    font.weight: Font.Medium
                }
                ColourPicker {
                    id: colours
                    anchors { right: parent.right; rightMargin: 7; verticalCenter: parent.verticalCenter }
                    width: 456
                    size: 48
                }
            }
            SwitchRow {
                width: parent.width
                visible: Desk.alone || Session.simulated
                label: qsTr("Other programs follow")
                detail: qsTr("Dark or bright like Pi-Deck. Some only notice it at their next start")
                on: Prefs.dressOthers
                onToggled: Prefs.dressOthers = !Prefs.dressOthers
            }
            ChoiceRow {
                width: parent.width
                label: qsTr("Language")
                detail: Prefs.language !== page.spoken ? qsTr("Applies after a restart of Pi-Deck") : ""
                options: [
                    { value: "system", label: qsTr("Like the system") },
                    { value: "de", label: "Deutsch" },
                    { value: "en", label: "English" }
                ]
                current: Prefs.language
                onPicked: value => {
                    Prefs.language = value;
                    if (value !== page.spoken)
                        page.confirmRequested(qsTr("Change the language now?"), qsTr("Pi-Deck starts again for this. Other programs keep running."),
                            qsTr("Start again"), () => Session.restartShell());
                }
            }
            ChoiceRow {
                width: parent.width
                label: qsTr("Next to the clock")
                options: [
                    { value: "temperature", label: qsTr("Heat") },
                    { value: "power", label: qsTr("Power") },
                    { value: "clock", label: qsTr("Clock") },
                    { value: "fan", label: qsTr("Fan") }
                ]
                current: Prefs.headline
                onPicked: value => Prefs.headline = value
            }
            SwitchRow {
                id: logo
                readonly property var offer: (Daemon.tweaks.tweaks ?? []).find(t => t.id === "boot-logo") ?? ({ on: false, possible: false, busy: false })
                Component.onCompleted: Daemon.loadTweaks()
                width: parent.width
                visible: offer.possible
                enabled: Daemon.connected && !offer.busy
                label: Fmt.tweak("boot-logo").label
                detail: offer.busy ? qsTr("Being set up, please do not pull the cable now") : Fmt.tweak("boot-logo").detail
                on: offer.on
                onToggled: Daemon.change("tweak", { id: "boot-logo", on: !on })
                Timer { interval: 2000; repeat: true; running: logo.offer.busy; onTriggered: Daemon.loadTweaks() }
            }
            SwitchRow {
                readonly property var offer: (Daemon.tweaks.tweaks ?? []).find(t => t.id === "login-screen") ?? ({ on: false, possible: false })
                width: parent.width
                visible: offer.possible
                enabled: Daemon.connected
                label: Fmt.tweak("login-screen").label
                detail: Fmt.tweak("login-screen").detail
                on: offer.on
                onToggled: Daemon.change("tweak", { id: "login-screen", on: !on })
            }
            SwitchRow {
                width: parent.width
                label: qsTr("Animations")
                detail: qsTr("Switched off, everything happens at once")
                on: Prefs.motion
                onToggled: Prefs.motion = !Prefs.motion
            }
            SwitchRow {
                width: parent.width
                label: qsTr("Show the frame rate")
                detail: qsTr("In the corner, to see how smooth it really is")
                on: Prefs.frameRate
                onToggled: Prefs.frameRate = !Prefs.frameRate
            }
        }
    }
    Component {
        id: start
        Column {
            id: startColumn
            spacing: 8
            readonly property bool own: Prefs.background.startsWith("own:")
            Connections {
                target: Pictures
                function onAdded(name: string): void { Prefs.background = "own:" + name; }
            }
            Panel {
                width: parent.width
                height: 148
                DeckText { x: 14; y: 10; text: qsTr("Background"); font.pixelSize: 15; font.weight: Font.Medium }
                ListView {
                    id: scenes
                    anchors { left: parent.left; right: parent.right; margins: 2; bottom: parent.bottom; bottomMargin: 4 }
                    height: 110
                    leftMargin: 12
                    rightMargin: 12
                    clip: true
                    orientation: ListView.Horizontal
                    spacing: 10
                    keyNavigationEnabled: false
                    cacheBuffer: 2000
                    model: [{ value: "add", label: qsTr("Own picture"), sign: "+" }]
                        .concat(Pictures.own.map((name, i) => ({ value: "own:" + name, label: qsTr("Own %1").arg(Pictures.own.length - i), source: Pictures.url(name) })))
                        .concat(Scenes.all.map(s => ({ value: s.id, label: s.label, source: Scenes.source(s.id + "-small.jpg") })))
                        .concat([{ value: Scenes.daily, label: qsTr("New every day"), sign: "1–" + Scenes.fitting(Theme.bright).length }, { value: Scenes.plain, label: qsTr("Without picture"), sign: "//" }])
                    Component.onCompleted: positionViewAtIndex(Math.max(0, model.findIndex(e => e.value === Prefs.background)), ListView.Contain)
                    delegate: PictureTile {
                        required property var modelData
                        y: 6
                        width: 156
                        height: 98
                        source: modelData.source ?? ""
                        label: modelData.label
                        sign: modelData.sign ?? ""
                        selected: modelData.value === Prefs.background
                        onChosen: {
                            if (modelData.value === "add")
                                page.pictureRequested(url => Pictures.add(url));
                            else
                                Prefs.background = modelData.value;
                        }
                    }
                }
            }
            Row {
                visible: startColumn.own
                width: parent.width
                spacing: 8
                ChoiceRow {
                    width: parent.width - remove.width - 8
                    label: qsTr("Visible part")
                    options: [
                        { value: 0, label: qsTr("Top") },
                        { value: 0.5, label: qsTr("Middle") },
                        { value: 1, label: qsTr("Bottom") }
                    ]
                    current: Prefs.backgroundCut
                    onPicked: value => Prefs.backgroundCut = value
                }
                DeckButton {
                    id: remove
                    height: 62
                    text: qsTr("Remove")
                    onClicked: {
                        const name = Prefs.background.slice(4);
                        Prefs.background = "sea";
                        Pictures.remove(name);
                    }
                }
            }
            ChoiceRow {
                width: parent.width
                label: qsTr("Programs")
                detail: qsTr("Pinned ones are always first")
                options: [
                    { value: "recent", label: qsTr("Last used first") },
                    { value: "name", label: qsTr("By name") }
                ]
                current: Prefs.startOrder
                onPicked: value => Prefs.startOrder = value
            }
            SwitchRow {
                width: parent.width
                label: qsTr("Games on the start page")
                detail: qsTr("What you have played last, here or from the PC")
                on: Prefs.startGames
                onToggled: Prefs.startGames = !Prefs.startGames
            }
            ChoiceRow {
                width: parent.width
                label: qsTr("Card on the right")
                detail: qsTr("Problems always show up")
                options: [
                    { value: "values", label: qsTr("Readings") },
                    { value: "today", label: qsTr("Day and weather") },
                    { value: "none", label: qsTr("None") }
                ]
                current: Prefs.startCard ? Prefs.startCardKind : "none"
                onPicked: value => {
                    Prefs.startCard = value !== "none";
                    if (value !== "none")
                        Prefs.startCardKind = value;
                }
            }
        }
    }
    Component {
        id: display
        Column {
            id: displayColumn
            spacing: 8
            // A screen nobody can read any more would be hard to repair.
            function arrange(name: string, before: var, wish: var): void {
                Desk.arrange(name, wish, false);
                page.trialRequested(qsTr("Is it fine like this?"), qsTr("Otherwise everything goes back to how it was."), qsTr("Keep"),
                    () => Desk.arrange(name, wish, true), () => Desk.arrange(name, before, false));
            }
            Repeater {
                model: Desk.outputs.length
                ScreenSettings {
                    required property int index
                    width: displayColumn.width
                    output: Desk.outputs[index] ?? ({ on: false, scale: 1, turn: 0, modes: [] })
                    several: Desk.outputs.length > 1
                    onWished: wish => displayColumn.arrange(output.name, now, wish)
                    onModesRequested: (names, current, callback) => page.pickRequested(qsTr("Resolution"), names, current, callback)
                }
            }
            SliderRow {
                width: parent.width
                visible: Backlight.available
                label: qsTr("Brightness")
                from: 0.05
                value: Backlight.level
                text: Fmt.percent(Backlight.level * 100)
                onMoved: value => Backlight.level = value
            }
            ActionRow {
                width: parent.width
                visible: Desk.alone || Session.simulated
                label: qsTr("Colours of the screen")
                detail: qsTr("Contrast, black level and tint, with a test picture")
                value: Tint.presets.find(p => p.value === Tint.preset)?.label ?? qsTr("Own")
                action: qsTr("Change")
                onRequested: page.openRequested("colours")
            }
            ChoiceRow {
                width: parent.width
                label: qsTr("Darken the screen")
                detail: qsTr("The next touch only wakes it up")
                options: [
                    { value: 0, label: qsTr("Never") },
                    { value: 2, label: qsTr("%1 min").arg(2) },
                    { value: 5, label: qsTr("%1 min").arg(5) },
                    { value: 10, label: qsTr("%1 min").arg(10) }
                ]
                current: Prefs.dimAfter
                onPicked: value => Prefs.dimAfter = value
            }
            SwitchRow {
                width: parent.width
                enabled: Prefs.dimAfter > 0
                label: qsTr("Clock while it is dark")
                detail: qsTr("Shows the time instead of the darkened page")
                on: Prefs.restClock
                onToggled: Prefs.restClock = !Prefs.restClock
            }
            ChoiceRow {
                width: parent.width
                visible: Desk.alone
                label: qsTr("Switch the screen off")
                detail: qsTr("Also over other programs. A video or a controller keeps it on")
                options: [
                    { value: 0, label: qsTr("Never") },
                    { value: 5, label: qsTr("%1 min").arg(5) },
                    { value: 15, label: qsTr("%1 min").arg(15) },
                    { value: 30, label: qsTr("%1 min").arg(30) }
                ]
                current: Prefs.offAfter
                onPicked: value => Prefs.offAfter = value
            }
            SwitchRow {
                width: parent.width
                visible: (Desk.alone || Session.simulated) && Session.canLock()
                label: qsTr("Lock with the screen off")
                detail: qsTr("Then the deck asks for your password. Super + L locks it at once.")
                on: Prefs.lockAsleep
                onToggled: on ? Prefs.lockAsleep = false : page.lockRequested(() => Prefs.lockAsleep = true)
            }
            ChoiceRow {
                width: parent.width
                visible: Desk.alone
                enabled: Tint.curves || Tint.matrix
                label: qsTr("Night light")
                detail: !enabled ? qsTr("The Raspberry Pi 5 needs a newer kernel for this") : Prefs.nightLight === "evening" ? qsTr("Warmer colours from %1 to %2").arg(Prefs.nightFrom + ":00").arg(Prefs.nightUntil + ":00") : qsTr("Warmer colours, easier on the eyes")
                options: [
                    { value: "off", label: qsTr("Off") },
                    { value: "evening", label: qsTr("In the evening") },
                    { value: "on", label: qsTr("Always") }
                ]
                current: Prefs.nightLight
                onPicked: value => Prefs.nightLight = value
            }
            ChoiceRow {
                width: parent.width
                visible: Desk.alone && Prefs.nightLight === "evening"
                label: qsTr("Begins")
                options: [17, 18, 19, 20, 21, 22].map(h => ({ value: h, label: h + ":00" }))
                current: Prefs.nightFrom
                onPicked: value => Prefs.nightFrom = value
            }
            ChoiceRow {
                width: parent.width
                visible: Desk.alone && Prefs.nightLight === "evening"
                label: qsTr("Ends")
                options: [5, 6, 7, 8, 9, 10].map(h => ({ value: h, label: h + ":00" }))
                current: Prefs.nightUntil
                onPicked: value => Prefs.nightUntil = value
            }
            ChoiceRow {
                width: parent.width
                visible: Desk.alone && Prefs.nightLight !== "off"
                label: qsTr("Strength of the night light")
                options: [
                    { value: 4800, label: qsTr("Slight") },
                    { value: 3800, label: qsTr("Medium") },
                    { value: 2900, label: qsTr("Strong") }
                ]
                current: Prefs.nightWarmth
                onPicked: value => Prefs.nightWarmth = value
            }
            SwitchRow {
                width: parent.width
                visible: Desk.alone || Session.simulated
                label: qsTr("Bar over other programs")
                detail: qsTr("With workspaces, the name of the window and the time. Games in full screen cover it.")
                on: Prefs.bar
                onToggled: Prefs.bar = !Prefs.bar
            }
            ChoiceRow {
                width: parent.width
                visible: Prefs.bar && (Desk.alone || Session.simulated)
                label: qsTr("Edge")
                options: [{ value: false, label: qsTr("Top") }, { value: true, label: qsTr("Bottom") }]
                current: Prefs.barBottom
                onPicked: value => Prefs.barBottom = value
            }
            SwitchRow {
                width: parent.width
                visible: Desk.alone
                label: qsTr("Readings over other programs")
                detail: qsTr("A slim line in a corner, also over games. Super + O switches it.")
                on: Prefs.overlay
                onToggled: Prefs.overlay = !Prefs.overlay
            }
            Panel {
                width: parent.width
                visible: Desk.alone && Prefs.overlay
                height: items.height + 56
                DeckText { x: 14; y: 12; text: qsTr("What is shown"); font.pixelSize: 15; font.weight: Font.Medium }
                Flow {
                    id: items
                    x: 14; y: 42
                    width: parent.width - 28
                    spacing: 6
                    Repeater {
                        model: [
                            { value: "clock", label: qsTr("Clock") }, { value: "temperature", label: qsTr("Heat") },
                            { value: "cpu", label: "CPU" }, { value: "gpu", label: "GPU" }, { value: "memory", label: "RAM" },
                            { value: "power", label: qsTr("Power") }, { value: "fan", label: qsTr("Fan") }, { value: "time", label: qsTr("Time") }
                        ]
                        DeckButton {
                            required property var modelData
                            text: modelData.label
                            selected: Prefs.overlayItems.includes(modelData.value)
                            Accessible.role: Accessible.CheckBox
                            onClicked: Prefs.overlayItems = selected ? Prefs.overlayItems.filter(i => i !== modelData.value) : Prefs.overlayItems.concat([modelData.value])
                        }
                    }
                }
            }
            ChoiceRow {
                width: parent.width
                visible: Desk.alone && Prefs.overlay
                label: qsTr("Corner")
                options: [
                    { value: "top-left", label: "↖" }, { value: "top-right", label: "↗" },
                    { value: "bottom-left", label: "↙" }, { value: "bottom-right", label: "↘" }
                ]
                current: Prefs.overlayCorner
                onPicked: value => Prefs.overlayCorner = value
            }
        }
    }
    Component { id: tiles; TileChooser {} }
    Component { id: sound; SoundSettings { owner: page } }
    Component { id: backup; BackupSettings { owner: page } }
    Component { id: games; GameSettings { owner: page } }
    Component { id: bluetooth; BluetoothSettings { owner: page } }
    Component { id: input; InputSettings { owner: page } }
    Component { id: programs; ProgramSettings { owner: page } }
    Component {
        id: messages
        Column {
            spacing: 8
            SwitchRow {
                width: parent.width
                enabled: Desk.alone
                label: qsTr("Quiet")
                detail: qsTr("Messages only go to the quick menu, important ones still appear")
                on: Prefs.quiet
                onToggled: Prefs.quiet = !Prefs.quiet
            }
            SwitchRow {
                width: parent.width
                label: qsTr("Warn over other programs")
                detail: qsTr("Heat and low voltage also while you play")
                on: Prefs.warnOutside
                onToggled: Prefs.warnOutside = !Prefs.warnOutside
            }
            DeckButton {
                visible: Desk.alone
                height: 52
                icon: "bell"
                text: qsTr("Send a message to try it")
                onClicked: Session.notify(qsTr("Hello from Pi-Deck"), qsTr("This is what messages look like. A touch leads to the program, the cross takes them away."), false)
            }
            DeckText {
                width: parent.width
                visible: !Desk.alone
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                color: Theme.quiet
                text: qsTr("On the desktop the messages come from the desktop itself.")
            }
        }
    }
    Component { id: controller; ControllerSettings { owner: page } }
    Component {
        id: control
        Column {
            spacing: 8
            ChoiceRow {
                width: parent.width
                label: qsTr("First page")
                detail: qsTr("Opens when Pi-Deck starts")
                options: [
                    { value: "start", label: qsTr("Start") },
                    { value: "apps", label: qsTr("Programs") },
                    { value: "monitor", label: qsTr("Monitor") }
                ]
                current: Prefs.startPage
                onPicked: value => Prefs.startPage = value
            }
            SwitchRow {
                width: parent.width
                label: qsTr("Hide the mouse pointer")
                detail: qsTr("Comes back as soon as you move it")
                on: Prefs.hidePointer
                onToggled: Prefs.hidePointer = !Prefs.hidePointer
            }
            ActionRow {
                width: parent.width
                label: qsTr("Keys")
                detail: Desk.alone ? qsTr("Super + H shows them anywhere") : ""
                action: qsTr("Show all")
                onRequested: page.keysRequested()
            }
        }
    }
    Component {
        id: edge
        Column {
            spacing: 8
            SwitchRow {
                width: parent.width
                visible: Desk.alone
                label: qsTr("Handle over other programs")
                detail: Prefs.edgeWay === "tap" ? qsTr("A tap opens the quick menu, holding it leads to the program before") : qsTr("Leads from every program to the quick menu")
                on: Prefs.edgeHandle
                onToggled: Prefs.edgeHandle = !Prefs.edgeHandle
            }
            ChoiceRow {
                width: parent.width
                visible: Desk.alone
                enabled: Prefs.edgeHandle
                label: qsTr("The handle reacts to")
                detail: qsTr("Swiping helps against touches by accident")
                options: [
                    { value: "tap", label: qsTr("Tapping") },
                    { value: "swipe", label: qsTr("Swiping") }
                ]
                current: Prefs.edgeWay
                onPicked: value => Prefs.edgeWay = value
            }
            ChoiceRow {
                width: parent.width
                label: qsTr("Depth of the area")
                detail: qsTr("So far from the edge a touch counts")
                options: [
                    { value: 12, label: qsTr("Slim") },
                    { value: 20, label: qsTr("Normal") },
                    { value: 32, label: qsTr("Wide") },
                    { value: 48, label: qsTr("Very wide") }
                ]
                current: Prefs.edgeWidth
                onPicked: value => Prefs.edgeWidth = value
            }
            ChoiceRow {
                width: parent.width
                label: qsTr("Length of the area")
                options: [
                    { value: 100, label: qsTr("Short") },
                    { value: 150, label: qsTr("Normal") },
                    { value: 300, label: qsTr("Long") },
                    { value: 600, label: qsTr("Whole edge") }
                ]
                current: Prefs.edgeLength
                onPicked: value => Prefs.edgeLength = value
            }
            ChoiceRow {
                width: parent.width
                label: qsTr("Height")
                options: [
                    { value: "top", label: qsTr("Top") },
                    { value: "middle", label: qsTr("Middle") },
                    { value: "bottom", label: qsTr("Bottom") }
                ]
                current: Prefs.edgePlace
                onPicked: value => Prefs.edgePlace = value
            }
            ChoiceRow {
                width: parent.width
                label: qsTr("Side")
                detail: qsTr("The quick menu comes from there too")
                options: [
                    { value: "left", label: qsTr("Left") },
                    { value: "right", label: qsTr("Right") }
                ]
                current: Prefs.edgeSide
                onPicked: value => Prefs.edgeSide = value
            }
            SwitchRow {
                width: parent.width
                label: qsTr("Swipe inside Pi-Deck")
                detail: qsTr("Pulls the quick menu in from the whole edge")
                on: Prefs.edgeSwipe
                onToggled: Prefs.edgeSwipe = !Prefs.edgeSwipe
            }
            ChoiceRow {
                width: parent.width
                visible: Desk.alone
                label: qsTr("Power button")
                detail: qsTr("Held for a long time it always switches off")
                options: [
                    { value: "ask", label: qsTr("Ask") },
                    { value: "off", label: qsTr("Switch off") },
                    { value: "screen", label: qsTr("Screen off") }
                ]
                current: Prefs.powerButton
                onPicked: value => Prefs.powerButton = value
            }
        }
    }
    Component {
        id: warnings
        Column {
            spacing: 8
            ChoiceRow {
                width: parent.width
                enabled: Daemon.connected
                label: qsTr("Warn about heat")
                detail: qsTr("From this temperature on, the Pi slows down at 85 °C")
                options: [
                    { value: 0, label: qsTr("Off") },
                    { value: 70, label: "70°" },
                    { value: 75, label: "75°" },
                    { value: 80, label: "80°" }
                ]
                current: page.config.warn_temp
                onPicked: value => Daemon.change("warn-temp", value)
            }
            Panel {
                width: parent.width
                height: 282
                Heading { x: 16; y: 12; text: qsTr("Last warnings") }
                Column {
                    x: 16; y: 48
                    width: parent.width - 32
                    Repeater {
                        model: Daemon.alerts.slice(0, 6)
                        ValueRow {
                            required property var modelData
                            width: parent.width
                            label: Fmt.alert(modelData.kind, modelData.temp_c)
                            value: Fmt.moment(modelData.time)
                        }
                    }
                }
                DeckText {
                    anchors.centerIn: parent
                    visible: Daemon.alerts.length === 0
                    text: qsTr("None so far.")
                    color: Theme.quiet
                }
            }
        }
    }
    Component {
        id: assistant
        Column {
            spacing: 8
            ChoiceRow {
                width: parent.width
                enabled: Daemon.connected
                label: qsTr("The AI may")
                options: [
                    { value: "off", label: qsTr("Nothing") },
                    { value: "read", label: qsTr("Only look") },
                    { value: "ask", label: qsTr("Ask") },
                    { value: "auto", label: qsTr("Fix small things") }
                ]
                current: Daemon.assistant.level
                onPicked: value => Daemon.change("assistant", value)
            }
            ChoiceRow {
                width: parent.width
                label: qsTr("Model")
                detail: qsTr("Smaller ones answer faster and use less of your plan")
                options: [
                    { value: "", label: qsTr("Automatic") },
                    { value: "haiku", label: "Haiku" },
                    { value: "sonnet", label: "Sonnet" },
                    { value: "opus", label: "Opus" }
                ]
                current: Prefs.assistantModel
                onPicked: value => Prefs.assistantModel = value
            }
            Panel {
                width: parent.width
                height: 212
                Column {
                    x: 16; y: 12
                    width: parent.width - 32
                    spacing: 4
                    Heading { text: qsTr("Help from the phone") }
                    DeckText {
                        width: parent.width
                        wrapMode: Text.Wrap
                        elide: Text.ElideNone
                        lineHeight: 1.2
                        color: Theme.quiet
                        font.pixelSize: 15
                        text: qsTr("Starts Claude Code in a terminal on this deck. The session then appears in the Claude app on your phone and in the browser. It can use the tools of the deck, and other commands only if you allow them there. It ends when you close the terminal.")
                    }
                }
                Row {
                    anchors { left: parent.left; bottom: parent.bottom; margins: 16 }
                    spacing: 8
                    DeckButton {
                        primary: true
                        height: 52
                        enabled: Chat.state === "ready"
                        text: qsTr("Start the session")
                        onClicked: Chat.openRemote()
                    }
                    DeckText {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: Chat.state !== "ready"
                        text: Chat.state === "missing" ? qsTr("Claude Code is not installed yet.") : qsTr("You are not signed in to Claude Code yet.")
                        color: Theme.quiet
                        font.pixelSize: 15
                    }
                }
            }
        }
    }
    Component {
        id: deck
        Column {
            id: deckColumn
            spacing: 8
            readonly property var host: Daemon.host
            readonly property var sessions: host.sessions ?? []
            // The choice before Pi-Deck, or anything else.
            readonly property string desktop: sessions.find(s => s.id !== "pideck")?.id ?? ""
            Component.onCompleted: {
                Daemon.loadHost();
                Network.scan();
            }

            // Asks for the password of an administrator first, so the next
            // question has to wait until the change is done.
            property string begun
            function begin(id: string): void {
                begun = id;
                Daemon.change("session", id);
            }
            Connections {
                target: Daemon
                enabled: deckColumn.begun !== ""
                function onHostChanged(): void {
                    if (Daemon.host.session === deckColumn.begun)
                        deckColumn.askToSwitch();
                }
                function onFailed(action: string): void { if (action === "change") deckColumn.begun = ""; }
            }
            function askToSwitch(): void {
                const name = Fmt.session(begun);
                begun = "";
                if (host.autologin)
                    page.confirmRequested(qsTr("Restart now?"), qsTr("After the restart the deck shows %1.").arg(name), qsTr("Restart"), () => Session.reboot());
                else
                    page.confirmRequested(qsTr("Log out now?"), qsTr("After you log in again the deck shows %1. Open programs are closed.").arg(name), qsTr("Log out"), () => Desk.logOut());
            }
            function choose(id: string): void {
                if (id !== "pideck" || !Network.keyWithDesktop) {
                    begin(id);
                    return;
                }
                const name = Network.name;
                page.inputRequested({
                    title: qsTr("First the Wi-Fi"), action: qsTr("Save"), secret: true, placeholder: qsTr("Password of %1").arg(name),
                    text: qsTr("The desktop keeps the password of %1 to itself. Enter it once, so that the deck finds the network without the desktop too.").arg(name),
                    check: text => text.length < 8 ? qsTr("A Wi-Fi password has at least 8 characters.") : "",
                    refused: () => page.confirmRequested(qsTr("Go on without Wi-Fi?"), qsTr("You can enter the password later under System, Network."), qsTr("Go on"), () => begin(id))
                }, password => {
                    joining.next = id;
                    Network.connectTo(name, password);
                });
            }
            Connections {
                id: joining
                property string next
                target: Network
                enabled: next !== ""
                function onJoined(name: string): void {
                    const id = joining.next;
                    joining.next = "";
                    deckColumn.begin(id);
                }
                function onJoinFailed(name: string, reason: string): void {
                    joining.next = "";
                    if (reason === "password")
                        page.noticeRequested(qsTr("That was not the right one."));
                }
            }

            SwitchRow {
                objectName: "desktopSwitch"
                width: parent.width
                enabled: Daemon.connected && deckColumn.sessions.some(s => s.id === "pideck") && !!deckColumn.host.session
                label: qsTr("Pi-Deck instead of the desktop")
                detail: qsTr("The deck starts straight into Pi-Deck, programs open in it. The desktop stays installed.")
                on: deckColumn.host.session === "pideck"
                onToggled: deckColumn.choose(on ? deckColumn.desktop : "pideck")
            }
            ActionRow {
                width: parent.width
                enabled: Daemon.connected && deckColumn.sessions.length > 1 && !!deckColumn.host.session
                opacity: enabled ? 1 : 0.45
                label: qsTr("After switching on")
                detail: deckColumn.host.autologin ? qsTr("Without asking for a password") : qsTr("After logging in")
                value: Fmt.session(deckColumn.host.session)
                onRequested: page.pickRequested(qsTr("What should start?"), deckColumn.sessions.map(s => s.name), Fmt.session(deckColumn.host.session),
                    name => deckColumn.choose(deckColumn.sessions.find(s => s.name === name).id))
            }
            SwitchRow {
                objectName: "autologin"
                width: parent.width
                enabled: Daemon.connected && ["sddm", "lightdm"].includes(deckColumn.host.login_screen) && !!deckColumn.host.session
                label: qsTr("Start without a password")
                detail: Daemon.connected && !deckColumn.host.login_screen ? qsTr("There is no login screen")
                    : qsTr("Whoever switches the deck on is in. SSH and changes to the system still ask for it.")
                on: deckColumn.host.autologin ?? false
                onToggled: Daemon.change("autologin", on ? "" : Session.user)
            }
            ActionRow {
                width: parent.width
                enabled: Daemon.connected
                label: qsTr("Name of the deck")
                detail: qsTr("That is how others find it in the network")
                value: deckColumn.host.hostname ?? Fmt.none
                onRequested: page.inputRequested({
                    title: qsTr("Name of the deck"), text: qsTr("Small letters, digits and hyphens. Programs that are open may only notice after a restart."),
                    value: deckColumn.host.hostname, action: qsTr("Rename"), placeholder: qsTr("Name"),
                    check: text => /^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$/.test(text) ? "" : qsTr("Only small letters, digits and hyphens, please.")
                }, name => Daemon.change("hostname", name))
            }
            RegionRows {
                width: parent.width
                onPickRequested: (title, entries, current, callback) => page.pickRequested(title, entries, current, callback)
            }
            ActionRow {
                objectName: "placeRow"
                width: parent.width
                label: qsTr("Place for the weather")
                detail: qsTr("Shown on the start page and behind the clock")
                value: Weather.place.name ?? qsTr("None")
                onRequested: page.placeRequested()
            }
            SwitchRow {
                width: parent.width
                enabled: Daemon.connected && typeof deckColumn.host.ssh === "boolean"
                label: qsTr("Access over SSH")
                detail: typeof deckColumn.host.ssh !== "boolean" ? qsTr("No SSH server is installed")
                    : Network.address ? qsTr("From other computers with your password, address %1").arg(Network.address) : qsTr("From other computers with your password")
                on: deckColumn.host.ssh ?? false
                onToggled: Daemon.change("ssh", !on)
            }
        }
    }
    Component {
        id: system
        Column {
            spacing: 8
            SwitchRow {
                width: parent.width
                visible: !Desk.alone
                label: qsTr("Open Pi-Deck on the desktop")
                detail: qsTr("After logging in, on top of the desktop")
                on: Prefs.autostart
                onToggled: Prefs.autostart = !Prefs.autostart
                height: 62
            }
            SwitchRow {
                width: parent.width
                enabled: Daemon.connected
                label: qsTr("Look for updates every day")
                detail: qsTr("Nothing is installed without asking")
                on: page.config.update_check ?? false
                onToggled: Daemon.change("update-check", !on)
            }
            ChoiceRow {
                width: parent.width
                enabled: Daemon.connected
                label: qsTr("Versions on offer")
                options: [
                    { value: "stable", label: qsTr("Finished") },
                    { value: "beta", label: qsTr("Previews too") }
                ]
                current: page.config.update_channel
                onPicked: value => Daemon.change("update-channel", value)
            }
            Item { width: 1; height: 6 }
            Row {
                spacing: 8
                DeckButton {
                    height: 52
                    text: qsTr("Show the setup again")
                    onClicked: page.setupRequested()
                }
                DeckButton {
                    height: 52
                    text: qsTr("Reset the settings")
                    onClicked: page.confirmRequested(qsTr("Reset the settings?"), qsTr("Look and controls go back to how they were in the beginning. Fan, clock and programs stay as they are."),
                        qsTr("Reset"), () => Prefs.reset())
                }
            }
        }
    }
    Component {
        id: about
        Panel {
            height: 422
            Column {
                x: 20; y: 16
                width: parent.width - 40
                Heading { text: "Pi-Deck " + Session.version; font.pixelSize: 24; height: 44 }
                ValueRow { width: parent.width; label: qsTr("System service"); value: Daemon.update.installed ?? Fmt.none }
                ValueRow { objectName: "ownAddress"; width: parent.width; label: qsTr("Address"); value: Network.address === "" ? qsTr("in no network") : Network.name === "" ? Network.address : Network.address + " · " + Network.name }
                ValueRow { width: parent.width; label: qsTr("Board"); value: (Daemon.machine.model ?? "").replace(/ Rev.*/, "") || Fmt.none }
                ValueRow { width: parent.width; label: qsTr("Kernel"); value: Daemon.machine.kernel ?? Fmt.none }
                ValueRow { width: parent.width; label: qsTr("Memory"); value: Fmt.gigabytes(Daemon.snapshot.memory?.total_mb) }
                ValueRow { width: parent.width; label: qsTr("Running for"); value: Fmt.duration(Daemon.snapshot.uptime_s) }
                ValueRow { width: parent.width; label: qsTr("Fonts"); value: "Inter, JetBrains Mono (OFL)" }
                ValueRow { width: parent.width; label: qsTr("Source code"); value: "github.com/Screase3D/Pi-Deck" }
            }
            SlashMeter {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 20 }
                height: 26
                bars: 56
                value: page.shown ? 0.72 : 0.1
            }
        }
    }
}
