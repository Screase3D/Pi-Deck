import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal openRequested(string id)
    signal launchRequested(string id)
    property string chosen: Prefs.lastProgram
    // Pinned ones first, then the order the user has chosen.
    readonly property var programs: {
        const place = (list, id) => list.includes(id) ? list.indexOf(id) : list.length;
        const recent = Prefs.startOrder === "recent" ? Prefs.recent : [];
        return Programs.list.map((p, i) => ({ p, rank: [place(Prefs.pinned, p.id), place(recent, p.id), i] }))
            .sort((a, b) => a.rank[0] - b.rank[0] || a.rank[1] - b.rank[1] || a.rank[2] - b.rank[2])
            .slice(0, 14).map(e => e.p);
    }
    readonly property var program: programs.find(p => p.id === chosen) ?? programs[0]
    readonly property var window: Desk.windows.find(w => w.program === program?.id)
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
        { key: "Enter", label: window ? qsTr("Continue") : qsTr("Start") },
        { key: "← →", label: qsTr("Choose a program") },
        { key: "Tab", label: qsTr("Next area") }
    ]
    readonly property string note: snapshot.simulated ? qsTr("Simulated readings") : ""

    onShownChanged: {
        if (!shown)
            return;
        hero.day = Math.floor((Date.now() - new Date().getTimezoneOffset() * 60000) / 86400000);
        hero.stir();
    }
    onChosenChanged: if (shown) hero.stir()

    function start(): void {
        if (program)
            launchRequested(program.id);
    }

    Backdrop {
        id: hero
        width: parent.width
        height: 410
        choice: Prefs.background
        cut: Prefs.backgroundCut
    }

    Column {
        anchors { left: parent.left; leftMargin: Theme.margin; right: status.visible ? status.left : parent.right; rightMargin: 24; bottom: hero.bottom; bottomMargin: 28 }
        spacing: 4
        DeckText {
            id: subtitle
            width: parent.width
            text: heading.about
        }
        DeckText {
            id: heading
            property string about
            readonly property string wantedText: page.program?.name ?? "Pi-Deck"
            readonly property string wantedAbout: page.program
                ? (page.program.comment || (page.program.game ? qsTr("Game") : qsTr("Program"))) : qsTr("No programs found yet")
            function take(): void {
                text = wantedText;
                about = wantedAbout;
            }
            Component.onCompleted: take()
            onWantedTextChanged: Theme.motion ? swap.restart() : take()
            onWantedAboutChanged: if (!swap.running) take()
            SequentialAnimation {
                id: swap
                NumberAnimation { targets: [heading, subtitle]; property: "opacity"; to: 0; duration: Theme.quick * 0.7 }
                ScriptAction { script: heading.take() }
                NumberAnimation { targets: [heading, subtitle]; property: "opacity"; to: 1; duration: Theme.normal }
            }
            width: parent.width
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
                text: page.window ? qsTr("Continue") : qsTr("Start")
                onClicked: page.start()
            }
            DeckButton {
                height: 58
                visible: !!page.window
                text: qsTr("End")
                fontSize: 16
                onClicked: Desk.close(page.window.id)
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
        visible: Prefs.startCard || page.problem !== ""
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
                Tap { onHit: page.openRequested("power") }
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
            running: Desk.windows.some(w => w.program === modelData.id)
            pinned: Prefs.pinned.includes(modelData.id)
            width: selected ? 226 : 136
            height: row.height
            Behavior on width { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }
            onActiveFocusChanged: if (activeFocus && Navigator.keyboard) page.chosen = modelData.id
            onHeld: Prefs.pin(modelData.id, !pinned)
            onActivated: {
                if (selected)
                    page.start();
                else
                    page.chosen = modelData.id;
            }
        }
    }
}
