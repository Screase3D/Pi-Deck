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

    readonly property var bootloader: Daemon.tweaks.bootloader ?? ({})
    Optimiser { id: optimiser }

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
                model: optimiser.tweaks.length
                SwitchRow {
                    required property int index
                    readonly property var one: optimiser.tweaks[index] ?? ({ id: "", on: false })
                    width: list.width
                    label: Fmt.tweak(one.id).label
                    detail: Fmt.tweak(one.id).detail
                    on: one.on
                    enabled: Daemon.connected
                    onToggled: Daemon.change("tweak", { id: one.id, on: !one.on })
                }
            }
            Repeater {
                model: optimiser.services.length
                SwitchRow {
                    required property int index
                    readonly property var one: optimiser.services[index] ?? ({ unit: "", enabled: false, seconds: 0 })
                    width: list.width
                    readonly property var words: Fmt.service(one.unit)
                    label: words ? words.label : ""
                    detail: [words ? words.detail : "", one.seconds >= 1 ? qsTr("took %1 s at the last start").arg(Math.round(one.seconds)) : ""].filter(t => t).join(", ")
                    on: one.enabled
                    enabled: Daemon.connected
                    onToggled: optimiser.wait(!one.enabled)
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
                    text: optimiser.working ? qsTr("One moment …") : optimiser.count === 0 ? qsTr("Set up for a handheld") : optimiser.count === 1 ? qsTr("One thing could be better") : qsTr("%1 things could be better").arg(optimiser.count)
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
                    text: optimiser.count === 0 ? qsTr("Everything that helps this deck is on.") : qsTr("Each switch can be taken back on its own.")
                }
                DeckButton {
                    objectName: "optimise"
                    width: parent.width
                    height: 50
                    primary: true
                    visible: optimiser.count > 0
                    enabled: Daemon.connected && !optimiser.working
                    text: qsTr("Switch on what makes sense")
                    onClicked: optimiser.begin()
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
