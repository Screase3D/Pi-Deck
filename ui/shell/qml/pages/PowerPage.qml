import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    readonly property var hints: [
        { key: "Enter", label: qsTr("Choose") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: Daemon.snapshot.simulated ? qsTr("Simulated readings") : qsTr("The last 10 minutes")

    property string graph: "watts"
    readonly property var power: Daemon.snapshot.power ?? {}
    readonly property var throttle: Daemon.snapshot.throttle
    readonly property var totals: Daemon.history.map(p => p.total_w).filter(w => w !== undefined && w !== null)
    readonly property real ceiling: Math.max(10, 2 * Math.ceil(Math.max(0, ...totals) * 0.6))
    readonly property var parts: [
        { label: qsTr("Processor"), watts: power.cpu_w, color: Theme.accent },
        { label: qsTr("RAM"), watts: power.ram_w, color: Theme.accentLight },
        { label: qsTr("Board"), watts: power.board_w, color: Theme.cool },
        { label: qsTr("Display, USB, SSD"), watts: power.base_w, color: Theme.neutral }
    ]
    // Cells have 3.7 V, about 85 % of their energy arrives as 5 V.
    readonly property real runtime: power.total_w > 0 ? Prefs.powerBank / 1000 * 3.7 * 0.85 / power.total_w * 3600 : NaN

    // Sent once the user stops tapping, so that the journal stays short.
    property real estimate: power.base_w ?? 4
    function adjust(by: real): void {
        estimate = Math.max(0, Math.min(30, Math.round((estimate + by) * 2) / 2));
        send.restart();
    }
    Timer {
        id: send
        interval: 900
        onTriggered: Daemon.change("base-watts", page.estimate)
    }
    Connections {
        target: Daemon
        function onSnapshotChanged(): void {
            if (!send.running)
                page.estimate = page.power.base_w ?? 4;
        }
    }

    readonly property int historyPoints: 150

    Segmented {
        anchors { right: parent.right; rightMargin: Theme.margin }
        y: 10
        padding: 18
        options: [{ value: "watts", label: qsTr("Power") }, { value: "volts", label: qsTr("Voltage") }]
        current: page.graph
        onPicked: value => page.graph = value
    }

    Panel {
        id: monitor
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68 }
        height: 422

        Item {
            id: numbers
            x: 16; y: 14
            width: parent.width - 32
            height: 56
            DeckText {
                id: watts
                anchors.bottom: parent.bottom
                text: Fmt.number(page.power.total_w, 1)
                font.family: Theme.display
                font.weight: Font.ExtraBold
                font.pixelSize: 50
                font.letterSpacing: -2
            }
            Heading {
                id: watt
                anchors { left: watts.right; leftMargin: 12; baseline: watts.baseline }
                text: qsTr("watts")
                font.pixelSize: 22
            }
            DeckText {
                anchors { left: watt.right; leftMargin: 12; right: volts.left; rightMargin: 12; baseline: watts.baseline }
                text: qsTr("with display, partly estimated")
                color: Theme.quiet
            }
            Heading {
                id: volts
                anchors { right: parent.right; baseline: watts.baseline }
                text: Fmt.volts(page.power.input_v)
                font.pixelSize: 22
            }
        }
        HistoryGraph {
            anchors { left: numbers.left; right: numbers.right; top: numbers.bottom; topMargin: 14 }
            height: 126
            labelWidth: 52
            values: page.graph === "watts" ? Daemon.history.map(p => p.total_w) : Daemon.history.map(p => p.input_v)
            from: page.graph === "watts" ? 0 : 4.6
            to: page.graph === "watts" ? page.ceiling : 5.2
            color: page.graph === "watts" ? Theme.accent : Theme.cool
            label: value => page.graph === "watts" ? Fmt.unit(value, 0, "W") : Fmt.unit(value, 1, "V")
        }
        Item {
            id: split
            anchors { left: numbers.left; right: numbers.right; top: numbers.bottom; topMargin: 158 }
            height: 52
            visible: page.power.total_w > 0
            Row {
                x: 8
                spacing: 4
                Repeater {
                    model: page.parts
                    Rectangle {
                        required property var modelData
                        width: Math.max(2, (split.width - 16 - 12) * (modelData.watts ?? 0) / Math.max(0.1, page.power.total_w ?? 0.1))
                        height: 20
                        color: modelData.color
                        antialiasing: true
                        transform: Matrix4x4 { matrix: Qt.matrix4x4(1, -0.36, 0, 3.6, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1) }
                    }
                }
            }
            Row {
                y: 28
                spacing: 18
                Repeater {
                    model: page.parts
                    Row {
                        required property var modelData
                        spacing: 6
                        Rectangle { width: 10; height: 10; color: parent.modelData.color; anchors.verticalCenter: parent.verticalCenter }
                        DeckText { text: parent.modelData.label; color: Theme.quiet; font.pixelSize: 14 }
                        DeckText { text: Fmt.watts(parent.modelData.watts); font.pixelSize: 14; font.weight: Font.DemiBold }
                    }
                }
            }
        }
        ProfilePicker {
            anchors { left: numbers.left; right: numbers.right; bottom: bank.top; bottomMargin: 14 }
            padding: 0
        }
        Item {
            id: bank
            anchors { left: numbers.left; right: numbers.right; bottom: parent.bottom; bottomMargin: 12 }
            height: Theme.touch
            DeckText { id: bankLabel; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Power bank") }
            DeckSlider {
                anchors { left: bankLabel.right; leftMargin: 12; right: capacity.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
                from: 5000; to: 40000; step: 1000
                value: Prefs.powerBank
                Accessible.name: bankLabel.text
                onMoved: value => Prefs.powerBank = value
            }
            DeckText {
                id: capacity
                anchors { right: time.left; verticalCenter: parent.verticalCenter }
                width: 100
                horizontalAlignment: Text.AlignRight
                text: Fmt.unit(Prefs.powerBank, 0, "mAh")
            }
            Heading {
                id: time
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                width: 140
                horizontalAlignment: Text.AlignRight
                text: Fmt.duration(page.runtime)
                color: Theme.accent
                font.pixelSize: 17
            }
        }
    }

    Panel {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: monitor.top }
        width: 316
        height: 422
        Column {
            x: 16; y: 16
            width: parent.width - 32
            Heading { text: qsTr("Supply"); height: 32 }
            ValueRow {
                width: parent.width
                label: qsTr("Voltage too low")
                value: !page.throttle ? Fmt.none : page.throttle.under_voltage ? qsTr("Yes, now") : page.throttle.under_voltage_seen ? qsTr("Was before") : qsTr("No")
                tone: page.throttle?.under_voltage || page.throttle?.under_voltage_seen ? Theme.errorText : Theme.text
            }
            ValueRow {
                width: parent.width
                label: qsTr("Slowed down")
                value: !page.throttle ? Fmt.none : page.throttle.throttled ? qsTr("Yes, now") : page.throttle.throttled_seen ? qsTr("Was before") : qsTr("No")
                tone: page.throttle?.throttled || page.throttle?.throttled_seen ? Theme.errorText : Theme.text
            }
            ValueRow {
                width: parent.width
                label: qsTr("Average")
                value: Fmt.watts(page.totals.length ? page.totals.reduce((a, b) => a + b, 0) / page.totals.length : null)
            }
            ValueRow {
                width: parent.width
                label: qsTr("Peak")
                value: Fmt.watts(page.totals.length ? Math.max(...page.totals) : null)
            }
            Item { width: 1; height: 14 }
            Stepper {
                width: parent.width
                enabled: Daemon.connected
                label: qsTr("Display, USB, SSD")
                value: Fmt.watts(page.estimate)
                canLess: page.estimate > 0
                canMore: page.estimate < 30
                onLess: page.adjust(-0.5)
                onMore: page.adjust(0.5)
            }
        }
        DeckText {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            color: Theme.quiet
            font.pixelSize: 15
            lineHeight: 1.2
            text: qsTr("The deck cannot measure these parts, so set them to match a USB power meter. The runtime follows from the draw, the power module reports no charge.")
        }
    }
}
