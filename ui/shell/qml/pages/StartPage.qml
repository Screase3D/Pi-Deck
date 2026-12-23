import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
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

    onShownChanged: if (shown && Theme.motion) swell.restart()
    onChosenChanged: if (shown && Theme.motion && !swell.running) swell.start()

    function start(): void {
        if (!program)
            return;
        Prefs.lastProgram = program.id;
        Programs.start(program.id);
    }

    Item {
        id: hero
        width: parent.width
        height: 410
        clip: true

        // Drawn for 1024 wide, wider windows enlarge the whole picture.
        Item {
            id: scene
            width: 1024
            height: 410
            scale: parent.width / width
            transformOrigin: Item.TopLeft
            Image { width: 1024; height: 410; source: "qrc:/images/hero.jpg"; asynchronous: true }
            Image {
                id: boat
                x: 464; y: 60.7
                width: 189.3; height: 204
                source: "qrc:/images/boat.png"
                asynchronous: true
                smooth: true
                transformOrigin: Item.Bottom
            }
            Image {
                id: waves
                x: -40; y: 277.3
                width: 1104; height: 132.7
                source: "qrc:/images/waves.png"
                asynchronous: true
            }
        }
        // The sea gets rough when the page opens or the choice changes and
        // calms down again, so that nothing is drawn while the deck rests.
        ParallelAnimation {
            id: swell
            SequentialAnimation {
                RotationAnimator { target: boat; to: 2.2; duration: 480; easing.type: Easing.OutSine }
                RotationAnimator { target: boat; to: -1.7; duration: 900; easing.type: Easing.InOutSine }
                RotationAnimator { target: boat; to: 1; duration: 1000; easing.type: Easing.InOutSine }
                RotationAnimator { target: boat; to: -0.4; duration: 1000; easing.type: Easing.InOutSine }
                RotationAnimator { target: boat; to: 0; duration: 900; easing.type: Easing.InOutSine }
            }
            SequentialAnimation {
                YAnimator { target: boat; to: 65.7; duration: 620; easing.type: Easing.OutSine }
                YAnimator { target: boat; to: 57.2; duration: 1000; easing.type: Easing.InOutSine }
                YAnimator { target: boat; to: 62.4; duration: 1100; easing.type: Easing.InOutSine }
                YAnimator { target: boat; to: 60.7; duration: 1200; easing.type: Easing.InOutSine }
            }
            SequentialAnimation {
                XAnimator { target: waves; to: -26; duration: 900; easing.type: Easing.OutSine }
                XAnimator { target: waves; to: -48; duration: 1300; easing.type: Easing.InOutSine }
                XAnimator { target: waves; to: -40; duration: 1700; easing.type: Easing.InOutSine }
            }
        }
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
            Behavior on width { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }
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
