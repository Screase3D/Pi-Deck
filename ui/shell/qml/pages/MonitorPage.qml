import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    readonly property var hints: [
        { key: "Tab", label: qsTr("Next area") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: Daemon.snapshot.simulated ? qsTr("Simulated readings") : ""

    readonly property var snapshot: Daemon.snapshot
    readonly property var cpu: snapshot.cpu ?? {}
    readonly property var throttle: snapshot.throttle

    readonly property int historyPoints: 150

    component Level: Item {
        property string label
        property var share
        property string value
        height: 36
        DeckText { width: 60; anchors.verticalCenter: parent.verticalCenter; text: parent.label; color: Theme.quiet }
        SlashMeter {
            anchors { left: parent.left; leftMargin: 70; right: parent.right; rightMargin: 86; verticalCenter: parent.verticalCenter }
            height: 20
            value: (parent.share ?? 0) / 100
        }
        DeckText {
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            text: parent.value
            font.family: Theme.display
            font.weight: Font.Bold
            font.pixelSize: 15
        }
    }

    Panel {
        id: load
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68 }
        height: 422

        Item {
            id: numbers
            x: 16; y: 10
            width: parent.width - 32
            height: 58
            DeckText {
                id: usage
                anchors.bottom: parent.bottom
                text: Fmt.percent(page.cpu.usage)
                font.family: Theme.display
                font.weight: Font.ExtraBold
                font.pixelSize: 50
                font.letterSpacing: -2
            }
            Heading {
                anchors { left: usage.right; leftMargin: 12; baseline: usage.baseline }
                text: qsTr("CPU")
                font.pixelSize: 22
            }
            DeckText {
                anchors { right: temperature.left; rightMargin: 12; baseline: usage.baseline }
                text: Fmt.clock(page.cpu.mhz)
                color: Theme.quiet
                font.family: Theme.display
                font.pixelSize: 17
            }
            Heading {
                id: temperature
                anchors { right: parent.right; baseline: usage.baseline }
                text: Fmt.temperature(page.snapshot.temp_c)
                font.pixelSize: 22
            }
        }
        Column {
            id: levels
            anchors { left: numbers.left; right: numbers.right; top: numbers.bottom; topMargin: 10 }
            Repeater {
                model: Math.min(8, page.cpu.cores?.length ?? 0)
                Level {
                    required property int index
                    width: levels.width
                    label: qsTr("Core %1").arg(index + 1)
                    share: page.cpu.cores?.[index]
                    value: Fmt.percent(page.cpu.cores?.[index])
                }
            }
            Level {
                width: levels.width
                visible: page.snapshot.gpu_usage !== undefined && page.snapshot.gpu_usage !== null
                label: qsTr("GPU")
                share: page.snapshot.gpu_usage
                value: Fmt.percent(page.snapshot.gpu_usage)
            }
            Level {
                width: levels.width
                label: qsTr("RAM")
                share: page.snapshot.memory?.total_mb ? 100 * page.snapshot.memory.used_mb / page.snapshot.memory.total_mb : 0
                value: Fmt.gigabytes(page.snapshot.memory?.used_mb)
            }
        }
        HistoryGraph {
            anchors { left: numbers.left; right: numbers.right; top: levels.bottom; topMargin: 8; bottom: parent.bottom; bottomMargin: 10 }
            labelWidth: 52
            from: 20
            to: 100
            values: Daemon.history.map(p => p.temp_c)
            label: value => value + "°"
        }
    }

    Panel {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: load.top }
        width: 316
        height: 422
        Column {
            x: 16; y: 14
            width: parent.width - 32
            Heading { text: qsTr("Storage"); height: 32 }
            ValueRow {
                width: parent.width
                label: qsTr("Free")
                value: page.snapshot.disk ? qsTr("%1 of %2").arg(Fmt.number(page.snapshot.disk.free_gb, 0)).arg(Fmt.unit(page.snapshot.disk.total_gb, 0, "GB")) : Fmt.none
            }
            ValueRow {
                width: parent.width
                label: qsTr("SSD")
                value: page.snapshot.ssd?.model ?? (Daemon.connected ? qsTr("not found") : Fmt.none)
            }
            ValueRow {
                width: parent.width
                visible: !!page.snapshot.ssd
                label: qsTr("Temperature")
                value: Fmt.temperature(page.snapshot.ssd?.temp_c)
            }
            ValueRow {
                width: parent.width
                visible: !!page.snapshot.ssd
                label: qsTr("Link")
                value: page.snapshot.ssd?.pcie_gen ? "PCIe Gen " + page.snapshot.ssd.pcie_gen : Fmt.none
            }
            Item { width: 1; height: 14 }
            Heading { text: qsTr("System"); height: 32 }
            ValueRow {
                width: parent.width
                label: qsTr("Slowed down")
                value: !page.throttle ? Fmt.none : page.throttle.throttled || page.throttle.freq_capped ? qsTr("Yes, now") : page.throttle.throttled_seen || page.throttle.freq_capped_seen ? qsTr("Was before") : qsTr("No")
                tone: page.throttle?.throttled || page.throttle?.freq_capped ? Theme.errorText : Theme.text
            }
            ValueRow {
                width: parent.width
                label: qsTr("Highest clock")
                value: Fmt.clock(page.cpu.limit_mhz)
            }
            ValueRow {
                width: parent.width
                label: qsTr("Kernel")
                value: Daemon.machine.page_size ? qsTr("%1K pages").arg(Daemon.machine.page_size / 1024) : Fmt.none
            }
            ValueRow {
                width: parent.width
                label: qsTr("Running for")
                value: Fmt.duration(page.snapshot.uptime_s)
            }
        }
    }
}
