import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal openRequested(string id)
    signal todayRequested
    signal moreRequested(var program)
    signal launchRequested(string id)
    property string chosen: Prefs.lastProgram
    // Pinned ones first, then the order the user has chosen.
    readonly property var programs: {
        const everything = Programs.list.concat(games);
        if (Prefs.startOrder === "name")
            everything.sort((a, b) => a.name.localeCompare(b.name));
        const place = (list, id) => list.includes(id) ? list.indexOf(id) : list.length;
        const recent = Prefs.startOrder === "recent" ? Prefs.recent : [];
        return everything.map((p, i) => ({ p, rank: [place(Prefs.pinned, p.id), place(recent, p.id) - (p.played && Prefs.startOrder === "recent" && !recent.includes(p.id) ? 0.5 : 0), i] }))
            .sort((a, b) => a.rank[0] - b.rank[0] || a.rank[1] - b.rank[1] || a.rank[2] - b.rank[2])
            .slice(0, 14).map(e => e.p);
    }
    // What was played, here or on another computer. New games wait in the library.
    readonly property var games: {
        if (!Prefs.startGames)
            return [];
        const known = Prefs.recent.concat(Prefs.pinned);
        const all = Games.list.map(g => ({ id: "game:" + g.path, name: g.title, comment: g.consoleName, cover: String(g.cover ?? ""), scene: String(g.scene ?? ""), game: true, path: g.path, played: (g.last ?? 0) > 0 }));
        for (const h of Streams.hosts)
            for (const a of h.apps)
                all.push({ id: "game:moonlight:" + h.id + "/" + a.name, name: a.name, comment: qsTr("on %1").arg(h.name), cover: String(a.cover ?? ""), scene: "", game: true, stream: { host: h.id, app: a.name } });
        return all.filter(g => known.includes(g.id) || g.played);
    }
    function isOpen(p: var): bool { return p?.path || p?.stream ? "game:" + Games.running.path === p.id : Desk.windows.some(w => w.program === p?.id); }
    readonly property var program: programs.find(p => p.id === chosen) ?? programs[0]
    readonly property var window: Desk.windows.find(w => w.program === (isOpen(program) && program.game && Games.running.entry ? Games.running.entry : program?.id))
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
    // Colours for everything on the picture, the header takes them as well.
    readonly property var ink: own.visible ? Theme.night : hero.ink
    readonly property string note: snapshot.simulated ? qsTr("Simulated readings") : ""

    onShownChanged: {
        if (!shown)
            return;
        hero.day = Math.floor((Date.now() - new Date().getTimezoneOffset() * 60000) / 86400000);
        hero.stir();
    }
    onChosenChanged: if (shown) hero.stir()

    function start(): void {
        if (window && program.game && isOpen(program))
            Desk.activate(window.id);
        else if (program?.stream)
            Streams.start(program.stream.host, program.stream.app);
        else if (program?.path)
            Games.start(program.path);
        else if (program)
            launchRequested(program.id);
    }

    Backdrop {
        id: hero
        width: parent.width
        height: 410
        choice: Prefs.background
        cut: Prefs.backgroundCut
    }
    // A game may bring a picture of its own along.
    Item {
        id: own
        anchors.fill: hero
        clip: true
        visible: opacity > 0
        opacity: page.program?.scene && scene.status === Image.Ready ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.slow } }
        Image {
            id: scene
            anchors.fill: parent
            source: page.program?.scene ?? ""
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            smooth: true
        }
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0; color: "transparent" }
                GradientStop { position: 0.45; color: Qt.rgba(20 / 255, 20 / 255, 19 / 255, 0.35) }
                GradientStop { position: 1; color: Theme.bright ? Qt.rgba(20 / 255, 20 / 255, 19 / 255, 0.75) : Theme.ground }
            }
        }
        Rectangle {
            visible: Theme.bright
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            height: 44
            gradient: Gradient {
                GradientStop { position: 0; color: Qt.rgba(Theme.ground.r, Theme.ground.g, Theme.ground.b, 0) }
                GradientStop { position: 1; color: Theme.ground }
            }
        }
    }

    Column {
        anchors { left: parent.left; leftMargin: Theme.margin; right: status.visible ? status.left : parent.right; rightMargin: 24; bottom: hero.bottom; bottomMargin: 28 }
        spacing: 4
        DeckText {
            id: subtitle
            width: parent.width
            text: heading.about
            color: page.ink.text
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
            color: page.ink.text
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
        readonly property bool today: Prefs.startCard && Prefs.startCardKind === "today"
        visible: Prefs.startCard || page.problem !== ""
        anchors { right: parent.right; rightMargin: Theme.margin; bottom: hero.bottom; bottomMargin: 28 }
        width: 300
        height: statusColumn.height + 32
        radius: 12
        color: Qt.rgba(Theme.surface.r, Theme.surface.g, Theme.surface.b, 0.94)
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
            TodayCard {
                width: parent.width
                visible: status.today
                Tap { margin: 10; onHit: page.todayRequested() }
            }
            Item {
                width: parent.width
                height: 32
                visible: !status.today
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
                visible: !status.today
                bars: 20
                // 30 °C is empty, 90 °C full.
                value: Math.max(0, Math.min(1, ((page.snapshot.temp_c ?? 30) - 30) / 60))
                limits: [0.35, 0.6, 0.83]
            }
            ProfilePicker { width: parent.width; padding: 0; visible: !status.today }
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
            running: page.isOpen(modelData)
            pinned: Prefs.pinned.includes(modelData.id)
            width: selected ? 226 : 136
            height: row.height
            Behavior on width { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }
            onActiveFocusChanged: if (activeFocus && Navigator.keyboard) page.chosen = modelData.id
            onHeld: page.moreRequested(modelData)
            onActivated: {
                if (selected)
                    page.start();
                else
                    page.chosen = modelData.id;
            }
        }
    }
}
