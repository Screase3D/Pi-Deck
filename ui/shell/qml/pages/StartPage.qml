import QtQuick
import PiDeck

Item {
    id: page

    signal openRequested(string id)
    property string chosen: Prefs.lastProgram
    readonly property var programs: Programs.list.slice(0, 14)
    readonly property var program: programs.find(p => p.id === chosen) ?? programs[0]
    readonly property var snapshot: Daemon.snapshot
    readonly property var throttle: snapshot.throttle ?? {}
    readonly property string problem: {
        if (throttle.under_voltage)
            return qsTr("Voltage too low, the deck slows down");
        if (throttle.throttled || throttle.soft_limit)
            return qsTr("Too hot, the deck slows down");
        if (throttle.under_voltage_seen)
            return qsTr("Voltage was too low since the start");
        return "";
    }

    readonly property var hints: [
        { key: "Enter", label: qsTr("Start") },
        { key: "← →", label: qsTr("Choose a program") },
        { key: "Tab", label: qsTr("Next area") }
    ]
    readonly property string note: snapshot.simulated ? qsTr("Simulated readings") : ""

    function start(): void {
        if (!program)
            return;
        Prefs.lastProgram = program.id;
        Programs.start(program.id);
    }

    Image {
        id: hero
        width: parent.width
        height: 410
        source: "qrc:/images/hero.jpg"
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: "#E6141413" }
                GradientStop { position: 0.55; color: "#00141413" }
            }
        }
        Rectangle {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            height: 130
            gradient: Gradient {
                GradientStop { position: 0; color: "#00141413" }
                GradientStop { position: 1; color: Theme.ground }
            }
        }
    }

    Column {
        anchors { left: parent.left; leftMargin: Theme.margin; right: status.left; rightMargin: 24; bottom: hero.bottom; bottomMargin: 28 }
        spacing: 4
        DeckText {
            width: parent.width
            text: page.program ? (page.program.comment || (page.program.game ? qsTr("Game") : qsTr("Program")))
                               : qsTr("No programs found yet")
        }
        DeckText {
            width: parent.width
            text: page.program?.name ?? "Pi-Deck"
            font.family: Theme.display
            font.weight: Font.ExtraBold
            font.pixelSize: 44
            font.letterSpacing: -1
            Accessible.role: Accessible.Heading
        }
        Item { width: 1; height: 6 }
        Row {
            spacing: 10
            DeckButton {
                height: 58
                padding: 34
                fontSize: 19
                primary: true
                visible: !!page.program
                text: qsTr("Start")
                onClicked: page.start()
            }
            DeckButton {
                height: 58
                text: qsTr("All programs")
                fontSize: 16
                onClicked: page.openRequested("apps")
            }
        }
    }

    Rectangle {
        id: status
        anchors { right: parent.right; rightMargin: Theme.margin; bottom: hero.bottom; bottomMargin: 28 }
        width: 300
        height: statusColumn.height + 32
        radius: 12
        color: Qt.rgba(30 / 255, 29 / 255, 27 / 255, 0.94)
        border.color: page.problem ? Theme.error : Theme.line

        Column {
            id: statusColumn
            x: 16; y: 16
            width: parent.width - 32
            spacing: 14

            DeckText {
                width: parent.width
                visible: page.problem.length > 0
                text: page.problem
                color: Theme.errorText
                font.weight: Font.DemiBold
                wrapMode: Text.Wrap
                TapHandler { onTapped: page.openRequested("power") }
            }
            Item {
                width: parent.width
                height: 32
                DeckText {
                    id: temperature
                    anchors.verticalCenter: parent.verticalCenter
                    text: Fmt.temperature(page.snapshot.temp_c)
                    font.family: Theme.display
                    font.weight: Font.ExtraBold
                    font.pixelSize: 30
                    font.letterSpacing: -1
                }
                DeckText {
                    anchors { right: parent.right; baseline: temperature.baseline }
                    text: Fmt.clock(page.snapshot.cpu?.mhz) + "  " + qsTr("Fan %1").arg(Fmt.percent(page.snapshot.fan?.percent))
                    color: Theme.quiet
                    font.family: Theme.display
                    font.pixelSize: 14
                }
            }
            SlashMeter {
                width: parent.width
                height: 26
                bars: 20
                // 30 °C is empty, 90 °C full.
                value: Math.max(0, Math.min(1, ((page.snapshot.temp_c ?? 30) - 30) / 60))
                limits: [0.35, 0.6, 0.83]
            }
            ProfilePicker { width: parent.width; padding: 0 }
        }
    }

    ListView {
        id: row
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 14 }
        height: 140
        leftMargin: Theme.margin
        rightMargin: Theme.margin
        orientation: ListView.Horizontal
        spacing: 12
        keyNavigationEnabled: false
        cacheBuffer: 2000
        model: page.programs
        delegate: AppTile {
            required property var modelData
            program: modelData
            selected: page.program?.id === modelData.id
            width: selected ? 226 : 136
            height: row.height
            Behavior on width { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
            onActiveFocusChanged: if (activeFocus && Navigator.keyboard) page.chosen = modelData.id
            onActivated: {
                if (selected)
                    page.start();
                else
                    page.chosen = modelData.id;
            }
        }
    }
}
