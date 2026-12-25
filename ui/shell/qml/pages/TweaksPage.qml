import QtQuick
import PiDeck

// Switches that make the system fit a handheld better.
Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal openRequested(string id)
    signal offerRequested(string title, string text, string action, var callback)
    readonly property var hints: [
        { key: "Enter", label: qsTr("Switch") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: qsTr("The history takes everything back")
    readonly property Item entry: rows.count > 0 ? rows.itemAt(0) : null
    onShownChanged: if (shown) Daemon.loadTweaks()

    readonly property var tweaks: (Daemon.tweaks.tweaks ?? []).filter(t => (t.possible || t.on) && !["boot-logo", "login-screen"].includes(t.id))
    // The others have a page of their own.
    readonly property var services: (Daemon.tweaks.services ?? []).filter(s => s.unit.includes("wait-online"))
    readonly property var bootloader: Daemon.tweaks.bootloader ?? ({})
    // Everything that is not yet how it should be.
    // A hole in the firewall is for those who need it.
    readonly property var open: tweaks.filter(t => !t.on && t.id !== "phone-door").map(t => ({ key: "tweak", value: { id: t.id, on: true } }))
        .concat(services.filter(s => s.enabled).map(s => ({ key: "service", value: { unit: s.unit, enabled: false } })))

    // One after the other, the service only does one thing at a time.
    property var waiting: []
    function next(): void {
        if (waiting.length === 0)
            return;
        const one = waiting[0];
        waiting = waiting.slice(1);
        Daemon.change(one.key, one.value);
    }
    Connections {
        target: Daemon
        function onDone(action: string): void { if (action === "change") page.next(); }
        // Somebody who does not enter the password does not want to be asked again.
        function onFailed(): void { page.waiting = []; }
    }

    Flickable {
        id: scroll
        anchors { left: parent.left; leftMargin: Theme.margin - 6; right: side.left; rightMargin: Theme.gap - 6; top: parent.top; topMargin: 62; bottom: parent.bottom }
        contentWidth: width
        contentHeight: list.height + 18
        clip: true
        interactive: contentHeight > height
        boundsBehavior: Flickable.StopAtBounds
        Column {
            id: list
            x: 6; y: 6
            width: parent.width - 12
            spacing: 8
            Repeater {
                id: rows
                // Counts, so that the focus stays when a state changes.
                model: page.tweaks.length
                SwitchRow {
                    required property int index
                    readonly property var one: page.tweaks[index] ?? ({ id: "", on: false })
                    width: list.width
                    label: Fmt.tweak(one.id).label
                    detail: Fmt.tweak(one.id).detail
                    on: one.on
                    enabled: Daemon.connected
                    onToggled: Daemon.change("tweak", { id: one.id, on: !one.on })
                }
            }
            Repeater {
                model: page.services.length
                SwitchRow {
                    required property int index
                    readonly property var one: page.services[index] ?? ({ unit: "", enabled: false, seconds: 0 })
                    width: list.width
                    readonly property var words: Fmt.service(one.unit)
                    label: words ? words.label : ""
                    detail: [words ? words.detail : "", one.seconds >= 1 ? qsTr("took %1 s at the last start").arg(Math.round(one.seconds)) : ""].filter(t => t).join(", ")
                    on: one.enabled
                    enabled: Daemon.connected
                    onToggled: Daemon.change("service", { unit: one.unit, enabled: !one.enabled })
                }
            }
        }
    }

    Column {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: parent.top; topMargin: 68 }
        width: 340
        spacing: Theme.gap
        Panel {
            width: parent.width
            height: advice.height + 32
            Column {
                id: advice
                x: 16; y: 16
                width: parent.width - 32
                spacing: 10
                Heading {
                    width: parent.width
                    text: page.waiting.length > 0 ? qsTr("One moment …") : page.open.length === 0 ? qsTr("Set up for a handheld") : page.open.length === 1 ? qsTr("One thing could be better") : qsTr("%1 things could be better").arg(page.open.length)
                    font.pixelSize: 19
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                }
                DeckText {
                    width: parent.width
                    wrapMode: Text.Wrap
                    elide: Text.ElideNone
                    lineHeight: 1.2
                    color: Theme.quiet
                    font.pixelSize: 15
                    text: page.open.length === 0 ? qsTr("Everything that helps this deck is on.") : qsTr("Each switch can be taken back on its own.")
                }
                DeckButton {
                    objectName: "optimise"
                    width: parent.width
                    height: 50
                    primary: true
                    visible: page.open.length > 0
                    enabled: Daemon.connected && page.waiting.length === 0
                    text: qsTr("Switch on what makes sense")
                    onClicked: {
                        page.waiting = page.open;
                        page.next();
                    }
                }
            }
        }
        Panel {
            width: parent.width
            height: boot.height + 32
            visible: page.bootloader.POWER_OFF_ON_HALT !== undefined
            readonly property bool saves: page.bootloader.POWER_OFF_ON_HALT === "1"
            Column {
                id: boot
                x: 16; y: 14
                width: parent.width - 32
                spacing: 8
                Heading { text: qsTr("Switched off"); font.pixelSize: 19 }
                DeckText {
                    width: parent.width
                    wrapMode: Text.Wrap
                    elide: Text.ElideNone
                    lineHeight: 1.2
                    color: Theme.quiet
                    font.pixelSize: 15
                    text: boot.parent.saves ? qsTr("The bootloader cuts the power completely.")
                                            : qsTr("The deck still draws about a watt. These two lines in the bootloader change that:")
                }
                DeckText { visible: !boot.parent.saves; text: "POWER_OFF_ON_HALT=1\nWAKE_ON_GPIO=0"; font.family: Theme.display; font.pixelSize: 15; elide: Text.ElideNone; lineHeight: 1.2 }
                DeckButton {
                    width: parent.width
                    height: 50
                    visible: !boot.parent.saves
                    icon: "terminal"
                    text: qsTr("Change it in the terminal")
                    onClicked: page.offerRequested(qsTr("Change the bootloader?"), qsTr("A terminal opens the settings of the bootloader. Add or change the two lines there, save with Ctrl + O and leave with Ctrl + X. It counts after a restart. Do not pull the cable while the deck restarts."), qsTr("Open"),
                        () => Programs.inTerminal(Places.home, ["sudo", "-E", "rpi-eeprom-config", "--edit"], true))
                }
            }
        }
    }
}
