import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal setupRequested
    signal confirmRequested(string title, string text, string action, var callback)
    readonly property var hints: [
        { key: "Enter", label: qsTr("Choose") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: "github.com/Screase3D/Pi-Deck"
    readonly property Item entry: groupItems.itemAt(Math.max(0, groups.findIndex(g => g.id === group)))

    property string group: "look"
    readonly property var groups: [
        { id: "look", label: qsTr("Look"), content: look },
        { id: "control", label: qsTr("Controls"), content: control },
        { id: "warnings", label: qsTr("Warnings"), content: warnings },
        { id: "assistant", label: qsTr("Assistant"), content: assistant },
        { id: "system", label: qsTr("System"), content: system },
        { id: "about", label: qsTr("About"), content: about }
    ]
    readonly property var config: Daemon.settings.config ?? ({})
    // The program has to start again to speak another language.
    property string spoken
    Component.onCompleted: spoken = Prefs.language

    Column {
        id: list
        x: Theme.margin
        y: 68
        width: 200
        spacing: Theme.buttonGap
        Repeater {
            id: groupItems
            model: page.groups
            DeckButton {
                required property var modelData
                width: list.width
                height: 52
                text: modelData.label
                selected: modelData.id === page.group
                Accessible.role: Accessible.PageTab
                onClicked: {
                    if (page.group === modelData.id)
                        return;
                    page.group = modelData.id;
                    if (Theme.motion)
                        enter.restart();
                }
            }
        }
    }
    Loader {
        id: content
        anchors { left: list.right; leftMargin: Theme.gap; right: parent.right; rightMargin: Theme.margin }
        y: 68
        height: 422
        sourceComponent: page.groups.find(g => g.id === page.group).content
        transform: Translate { id: slide }
        ParallelAnimation {
            id: enter
            NumberAnimation { target: content; property: "opacity"; from: 0; to: 1; duration: Theme.normal }
            NumberAnimation { target: slide; property: "y"; from: 14; to: 0; duration: Theme.normal; easing.type: Easing.OutCubic }
        }
    }

    Component {
        id: look
        Column {
            spacing: 8
            ChoiceRow {
                width: parent.width
                label: qsTr("Colour")
                options: Theme.accents
                current: Prefs.accent
                onPicked: value => Prefs.accent = value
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
                label: qsTr("Hide the mouse pointer")
                detail: qsTr("Comes back as soon as you move it")
                on: Prefs.hidePointer
                onToggled: Prefs.hidePointer = !Prefs.hidePointer
            }
            SwitchRow {
                width: parent.width
                label: qsTr("Quick menu from the edge")
                detail: qsTr("Swipe in from the right")
                on: Prefs.edgeSwipe
                onToggled: Prefs.edgeSwipe = !Prefs.edgeSwipe
            }
            Item { width: 1; height: 6 }
            Flow {
                width: parent.width
                spacing: 20
                KeyHint { key: "M"; label: qsTr("Quick menu") }
                KeyHint { key: "Tab"; label: qsTr("Next area") }
                KeyHint { key: "F11"; label: qsTr("Full screen") }
                KeyHint { key: "Esc"; label: qsTr("Back") }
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
            SwitchRow {
                width: parent.width
                label: qsTr("Warn over other programs")
                detail: qsTr("Heat and low voltage also while you play")
                on: Prefs.warnOutside
                onToggled: Prefs.warnOutside = !Prefs.warnOutside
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
        id: system
        Column {
            spacing: 8
            SwitchRow {
                width: parent.width
                label: qsTr("Open Pi-Deck after switching on")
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
