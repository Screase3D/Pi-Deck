import QtQuick
import PiDeck

// Games and programs of another computer.
Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal openRequested(string id)
    signal launchRequested(string id)
    signal menuRequested(string title, string text, var entries, var callback, var refused)
    readonly property bool ready: Streams.hosts.length > 0
    readonly property var hints: ready ? [
        { key: "Enter", label: qsTr("Connect") },
        { key: "← →", label: qsTr("Choose") },
        { key: "Esc", label: qsTr("Back") }
    ] : [{ key: "Esc", label: qsTr("Back") }]
    readonly property string note: ""
    readonly property Item entry: list.contentWidth > 0 ? list.itemAtIndex(Math.max(0, apps.findIndex(a => a.name === app.name))) : null

    readonly property var host: Streams.hosts.find(h => h.id === Prefs.streamHost) ?? Streams.hosts[0] ?? ({})
    readonly property var apps: host.apps ?? []
    property string chosen
    readonly property var app: apps.find(a => a.name === chosen) ?? apps[0] ?? ({})
    readonly property bool waking: Streams.waking.host !== undefined && Streams.waking.host === host.id
    readonly property bool awake: host.state === "on"

    function connect(): void {
        if (waking)
            Streams.cancel();
        else if (app.name !== undefined)
            Streams.start(host.id, app.name);
    }
    function chooseHost(): void {
        menuRequested(qsTr("Which computer?"), "", Streams.hosts.map(h => ({ id: h.id, label: h.name, icon: "display", marked: h.id === host.id, detail: h.state === "on" ? qsTr("is on") : h.state === "off" ? qsTr("sleeps or is off") : "" }))
            .concat([{ id: "", label: qsTr("Pair another one"), icon: "plus" }]), id => {
                if (id === "")
                    page.launchRequested(Streams.entry);
                else
                    Prefs.streamHost = id;
            }, null);
    }

    DeckButton {
        anchors { right: parent.right; rightMargin: Theme.margin }
        y: 10
        visible: page.ready
        icon: "display"
        text: page.host.name ?? ""
        onClicked: page.chooseHost()
    }

    // The way from there to here.
    Panel {
        id: way
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: 14; top: parent.top; topMargin: 68 }
        height: 176
        visible: page.ready
        clip: true
        readonly property color line: "#57534a"
        Rectangle {
            id: tower
            x: 40; y: 34
            width: 40; height: 108
            radius: 3
            color: Theme.raised
            border { width: 2; color: way.line }
            Rectangle { x: 9; y: 12; width: 22; height: 3; color: way.line }
            Rectangle { x: 9; y: 20; width: 22; height: 3; color: way.line }
            Rectangle {
                x: 15; y: 38
                width: 10; height: 10
                radius: 5
                color: page.awake ? Theme.accent : page.waking ? Theme.accentLight : way.line
                Behavior on color { ColorAnimation { duration: Theme.slow } }
                SequentialAnimation on opacity {
                    running: page.waking && page.shown && Theme.motion
                    loops: Animation.Infinite
                    alwaysRunToEnd: true
                    NumberAnimation { to: 0.2; duration: 500 }
                    NumberAnimation { to: 1; duration: 500 }
                }
            }
        }
        Rectangle {
            id: monitor
            x: 92; y: 30
            width: 158; height: 94
            radius: 5
            color: Theme.ground
            border { width: 3; color: way.line }
            Image {
                anchors { fill: parent; margins: 6 }
                source: page.app.cover || Scenes.source("sea-small.jpg")
                fillMode: Image.PreserveAspectCrop
                opacity: page.awake ? 1 : 0.18
                Behavior on opacity { NumberAnimation { duration: Theme.slow } }
            }
        }
        Rectangle { anchors { horizontalCenter: monitor.horizontalCenter; top: monitor.bottom } width: 16; height: 12; color: way.line }
        Rectangle { anchors { horizontalCenter: monitor.horizontalCenter; top: monitor.bottom; topMargin: 12 } width: 66; height: 6; color: way.line }
        Row {
            id: bars
            anchors { left: monitor.right; leftMargin: 30; right: deck.left; rightMargin: 30; verticalCenter: monitor.verticalCenter }
            property int lit: page.awake ? 6 : 0
            Timer {
                running: page.waking && page.shown
                interval: 350
                repeat: true
                onTriggered: bars.lit = (bars.lit + 1) % 7
                onRunningChanged: bars.lit = Qt.binding(() => page.awake ? 6 : 0)
            }
            Repeater {
                model: 6
                Item {
                    required property int index
                    width: bars.width / 6
                    height: 34
                    Rectangle {
                        anchors.centerIn: parent
                        width: 13; height: 34
                        color: parent.index < bars.lit ? Theme.accent : way.line
                        opacity: parent.index < bars.lit ? 1 : 0.7
                        Behavior on color { ColorAnimation { duration: Theme.normal } }
                        transform: Matrix4x4 { matrix: Qt.matrix4x4(1, -0.36, 0, 6, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1) }
                    }
                }
            }
        }
        Rectangle {
            id: deck
            anchors { right: parent.right; rightMargin: 40; verticalCenter: parent.verticalCenter }
            width: 138; height: 130
            radius: 12
            color: Theme.raised
            border { width: 3; color: way.line }
            Rectangle {
                x: 12; y: 12
                width: parent.width - 24; height: 66
                color: Theme.ground
                Image {
                    anchors.fill: parent
                    source: page.app.cover || Scenes.source("sea-small.jpg")
                    fillMode: Image.PreserveAspectCrop
                    opacity: page.awake ? 0.55 : 0.1
                    Behavior on opacity { NumberAnimation { duration: Theme.slow } }
                }
            }
            Grid {
                x: 13; y: 88
                columns: 10
                spacing: 2
                Repeater { model: 30; Rectangle { width: 6; height: 8; color: way.line } }
            }
            Rectangle { x: 98; y: 88; width: 27; height: 28; radius: 3; color: way.line }
        }
        DeckText {
            anchors { bottom: parent.bottom; bottomMargin: 10; horizontalCenter: bars.horizontalCenter }
            text: page.waking ? qsTr("wakes up …") : page.host.running ? qsTr("%1 is running").arg(page.host.running) : page.awake ? qsTr("ready") : page.host.state === "off" ? (page.host.wakes ? qsTr("sleeps, will be woken") : qsTr("cannot be reached")) : qsTr("looking …")
            color: Theme.quiet
            font.pixelSize: 14
        }
    }
    ListView {
        id: list
        anchors { left: way.left; leftMargin: -6; right: way.right; rightMargin: -6; top: way.bottom; topMargin: 6; bottom: parent.bottom }
        orientation: ListView.Horizontal
        leftMargin: 6
        rightMargin: 6
        spacing: 12
        clip: true
        keyNavigationEnabled: false
        interactive: contentWidth > width
        boundsBehavior: Flickable.StopAtBounds
        cacheBuffer: 800
        visible: page.ready
        // Counts, so that nothing is built anew when only a state changes.
        model: page.apps.length
        delegate: GameTile {
            required property int index
            readonly property var one: page.apps[index] ?? ({})
            y: 6
            width: 148
            height: list.height - 14
            game: ({ title: one.name, cover: one.cover, console: "stream" + index, consoleName: page.host.name })
            selected: one.name === page.app.name
            onChosen: page.chosen = one.name
            onStarted: page.connect()
        }
    }

    Panel {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: parent.top; topMargin: 68; bottom: parent.bottom; bottomMargin: 10 }
        width: 330
        visible: page.ready
        Column {
            x: 16; y: 14
            width: parent.width - 32
            spacing: 6
            component Words: DeckText { color: Theme.quiet; font.pixelSize: 14 }
            Words { text: qsTr("Resolution") }
            Segmented {
                width: parent.width
                stretch: true
                padding: 2
                buttonHeight: 46
                options: [{ value: "1024x600", label: "1024 × 600" }, { value: "720", label: "720p" }, { value: "1080", label: "1080p" }]
                current: Prefs.streamSize
                onPicked: value => Prefs.streamSize = value
            }
            Words { text: qsTr("Frame rate") }
            Segmented {
                width: parent.width
                stretch: true
                padding: 2
                buttonHeight: 46
                options: [{ value: 30, label: qsTr("%1 fps").arg(30) }, { value: 60, label: qsTr("%1 fps").arg(60) }]
                current: Prefs.streamFps
                onPicked: value => Prefs.streamFps = value
            }
            Words { text: qsTr("Video format, HEVC is easier for the Pi 5") }
            Segmented {
                width: parent.width
                stretch: true
                padding: 2
                buttonHeight: 46
                options: [{ value: "auto", label: "Auto" }, { value: "HEVC", label: "HEVC" }, { value: "H.264", label: "H.264" }]
                current: Prefs.streamCodec
                onPicked: value => Prefs.streamCodec = value
            }
            Item { width: 1; height: 2 }
            Row {
                width: parent.width
                Words { id: rate; width: 62; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Bit rate") }
                DeckSlider {
                    width: parent.width - rate.width - 74
                    height: 40
                    from: 5
                    to: 50
                    step: 5
                    value: Prefs.streamRate
                    Accessible.name: qsTr("Bit rate")
                    onMoved: value => Prefs.streamRate = Math.round(value)
                }
                DeckText { width: 74; anchors.verticalCenter: parent.verticalCenter; horizontalAlignment: Text.AlignRight; text: Fmt.unit(Prefs.streamRate, 0, "Mbit"); font.pixelSize: 15; font.weight: Font.DemiBold }
            }
        }
        Row {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
            spacing: 8
            DeckButton {
                width: parent.width - (stop.visible ? 66 : 0)
                height: 58
                primary: !page.waking
                fontSize: 18
                icon: page.waking ? "stop" : "play"
                text: page.waking ? qsTr("Stop waiting") : page.awake || !page.host.wakes ? qsTr("Connect") : qsTr("Wake and connect")
                onClicked: page.connect()
            }
            DeckButton {
                id: stop
                width: 58; height: 58
                padding: 0
                visible: !!page.host.running
                icon: "stop"
                Accessible.name: qsTr("End %1 on the computer").arg(page.host.running ?? "")
                onClicked: Streams.quit(page.host.id)
            }
        }
    }

    // Nothing there yet.
    Column {
        anchors { centerIn: parent; verticalCenterOffset: 10 }
        width: 600
        spacing: 14
        visible: !page.ready
        Glyph { anchors.horizontalCenter: parent.horizontalCenter; name: "display"; tone: Theme.accent; size: 54 }
        Heading { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: Streams.installed ? qsTr("Pair your computer") : qsTr("Play games from your computer here"); font.pixelSize: 24 }
        DeckText {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            lineHeight: 1.25
            color: Theme.quiet
            text: Streams.installed ? qsTr("Moonlight finds computers in the same network by itself. Choose yours and type the number it shows into Sunshine on the computer. After that everything is here.")
                                    : qsTr("Sunshine runs on the computer and sends the picture, Moonlight shows it on the deck. Both are free. It works with Windows, Linux and macOS.")
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 10
            DeckButton { height: 52; primary: true; text: Streams.installed ? qsTr("Open Moonlight") : qsTr("Get Moonlight"); onClicked: Streams.installed ? page.launchRequested(Streams.entry) : page.openRequested("catalog") }
        }
    }
}
