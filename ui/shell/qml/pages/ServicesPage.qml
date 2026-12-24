import QtQuick
import PiDeck

// What runs in the background and starts with the deck.
Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal catalogRequested(string group)
    readonly property var hints: [
        { key: "Enter", label: qsTr("Switch") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: qsTr("The history takes everything back")
    readonly property Item entry: rows.count > 0 ? rows.itemAt(0) : null
    property bool loaded: false
    onShownChanged: if (shown) Daemon.loadServices()
    Connections {
        target: Daemon
        function onServicesChanged(): void { page.loaded = true; }
    }

    // Those we can say something about come first, what is off does not move.
    readonly property var units: Daemon.services.slice().sort((a, b) => rank(a) - rank(b) || a.unit.localeCompare(b.unit))
    function rank(one: var): int { return one.useful ? 0 : Fmt.service(one.unit) ? 1 : 2; }
    // Some belong together, then the name tells them apart.
    function labelOf(one: var): string {
        const label = Fmt.service(one.unit)?.label;
        if (!label)
            return one.about || Fmt.unitName(one.unit);
        return units.some(u => u.unit !== one.unit && Fmt.service(u.unit)?.label === label) ? label + " (" + Fmt.unitName(one.unit) + ")" : label;
    }
    readonly property var running: units.filter(u => u.active && u.memory > 0)
    readonly property real memory: running.reduce((sum, u) => sum + u.memory, 0)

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
                model: page.units.length
                SwitchRow {
                    required property int index
                    readonly property var one: page.units[index] ?? ({ unit: "", about: "", enabled: false, seconds: 0, memory: 0 })
                    readonly property var words: Fmt.service(one.unit)
                    width: list.width
                    label: page.labelOf(one)
                    detail: [words ? words.detail : Fmt.unitName(one.unit), one.memory > 1e6 ? Fmt.unit(one.memory / 1e6, 0, "MB") : "", one.enabled && one.seconds >= 1 ? qsTr("%1 s at the start").arg(Math.round(one.seconds)) : ""].filter(t => t).join(" · ")
                    on: one.enabled
                    enabled: Daemon.connected
                    onToggled: Daemon.change("service", { unit: one.unit, enabled: !one.enabled })
                }
            }
        }
    }
    DeckText {
        anchors.centerIn: scroll
        visible: page.units.length === 0
        color: Theme.quiet
        text: !Daemon.connected ? qsTr("The system service does not answer.") : page.loaded ? qsTr("Nothing here.") : qsTr("One moment …")
    }

    Column {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: parent.top; topMargin: 68 }
        width: 320
        spacing: Theme.gap
        Panel {
            width: parent.width
            height: words.height + 32
            Column {
                id: words
                x: 16; y: 16
                width: parent.width - 32
                spacing: 10
                Heading {
                    width: parent.width
                    font.pixelSize: 19
                    text: page.memory > 0 ? qsTr("%1 in the background").arg(Fmt.unit(page.memory / 1e6, 0, "MB")) : qsTr("Services")
                }
                DeckText {
                    width: parent.width
                    wrapMode: Text.Wrap
                    elide: Text.ElideNone
                    lineHeight: 1.2
                    color: Theme.quiet
                    font.pixelSize: 15
                    text: qsTr("Off ends a service and leaves it out at the next start. What the deck needs for picture, sound, network and SSH is not on the list.")
                }
            }
        }
        Panel {
            width: parent.width
            height: more.height + 32
            Column {
                id: more
                x: 16; y: 14
                width: parent.width - 32
                spacing: 8
                Heading { text: qsTr("More services"); font.pixelSize: 19 }
                DeckText {
                    width: parent.width
                    wrapMode: Text.Wrap
                    elide: Text.ElideNone
                    lineHeight: 1.2
                    color: Theme.quiet
                    font.pixelSize: 15
                    text: qsTr("Security updates at night, the deck in a browser, Docker and others.")
                }
                DeckButton {
                    width: parent.width
                    height: 50
                    icon: "plus"
                    enabled: page.loaded || !Daemon.connected
                    text: qsTr("Discover services")
                    onClicked: page.catalogRequested("services")
                }
            }
        }
    }
}
