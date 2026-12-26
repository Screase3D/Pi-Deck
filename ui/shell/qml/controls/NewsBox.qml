import QtQuick
import PiDeck

// What has changed, after an update or on request.
Item {
    id: box

    property var versions: []
    property bool shown: false
    signal closed

    readonly property string missing: Daemon.findings.find(f => f.id === "parts-missing")?.args?.names ?? ""
    readonly property bool fetching: Daemon.appStatus.phase === "installing" && missing !== ""

    // What was missing is there now, or it is still missing.
    Connections {
        target: Daemon
        enabled: box.shown
        function onProgramsMoved(): void { Daemon.checkHealth(); }
    }

    // Everything after this version, or all of it.
    function open(since: string): void {
        versions = Session.news(since);
        if (versions.length === 0)
            return;
        scroll.contentY = 0;
        shown = true;
        opacity = 1;
        done.forceActiveFocus();
    }
    function close(): void {
        shown = false;
        opacity = 0;
        closed();
    }
    function move(by: real): void { scroll.contentY = Math.max(0, Math.min(scroll.contentHeight - scroll.height, scroll.contentY + by)); }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }
    Keys.onPressed: event => {
        const steps = { [Qt.Key_Down]: 70, [Qt.Key_Up]: -70, [Qt.Key_PageDown]: 330, [Qt.Key_PageUp]: -330 };
        if (steps[event.key] === undefined)
            return;
        event.accepted = true;
        box.move(steps[event.key]);
    }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.88 }
    MouseArea { anchors.fill: parent; enabled: box.shown; onClicked: box.close() }

    Panel {
        anchors.centerIn: parent
        scale: 0.96 + 0.04 * box.opacity
        width: 800
        height: 528
        MouseArea { anchors.fill: parent }
        DeckText {
            id: title
            x: 28; y: 20
            text: qsTr("What is new")
            font.family: Theme.display
            font.weight: Font.ExtraBold
            font.pixelSize: 30
            font.letterSpacing: -0.5
            Accessible.role: Accessible.Heading
        }
        DeckButton {
            id: done
            objectName: "newsDone"
            anchors { right: parent.right; rightMargin: 20; top: parent.top; topMargin: 16 }
            height: 48
            primary: true
            text: qsTr("Let's go")
            onClicked: box.close()
        }
        // An update brings only itself, not what goes with it.
        Rectangle {
            id: more
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 14 }
            height: 72
            visible: box.missing !== "" || box.fetching
            radius: Theme.radius
            color: Theme.raised
            border.color: Theme.accent
            Column {
                anchors { left: parent.left; leftMargin: 18; right: fetch.left; rightMargin: 14; verticalCenter: parent.verticalCenter }
                spacing: 2
                DeckText { width: parent.width; text: box.fetching ? qsTr("The packages are being installed") : qsTr("Some of it needs more packages from Debian"); font.pixelSize: 16; font.weight: Font.DemiBold }
                DeckText { width: parent.width; text: box.missing; color: Theme.quiet; font.pixelSize: 14 }
            }
            DeckButton {
                id: fetch
                objectName: "newsFetch"
                anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                height: 48
                icon: "download"
                enabled: !box.fetching
                text: box.fetching ? qsTr("One moment …") : qsTr("Install")
                onClicked: Daemon.carryOut({ do: "add-parts" })
            }
        }
        Flickable {
            id: scroll
            anchors { left: parent.left; right: parent.right; top: title.bottom; bottom: more.visible ? more.top : parent.bottom; leftMargin: 28; rightMargin: 20; topMargin: 16; bottomMargin: 6 }
            contentWidth: width
            contentHeight: list.height + 20
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Behavior on contentY { enabled: !scroll.moving; NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }
            Column {
                id: list
                width: parent.width - 12
                spacing: 18
                Repeater {
                    model: box.versions.length
                    Column {
                        id: entry
                        required property int index
                        readonly property var news: box.versions[index] ?? ({ points: [] })
                        width: list.width
                        spacing: 6
                        Row {
                            spacing: 12
                            DeckText {
                                id: number
                                text: entry.news.version ?? ""
                                color: Theme.accent
                                font.family: Theme.display
                                font.weight: Font.ExtraBold
                                font.pixelSize: 19
                            }
                            DeckText {
                                anchors.baseline: number.baseline
                                text: entry.news.title ?? ""
                                font.weight: Font.DemiBold
                                font.pixelSize: 18
                            }
                        }
                        Repeater {
                            model: entry.news.points
                            Item {
                                id: point
                                required property var modelData
                                width: entry.width
                                height: words.height + (modelData.head ? 6 : 0)
                                Rectangle { visible: !point.modelData.head; x: 2; y: 9; width: 5; height: 5; radius: 2.5; color: Theme.quiet }
                                DeckText {
                                    id: words
                                    x: point.modelData.head ? 0 : 18
                                    anchors.bottom: parent.bottom
                                    width: parent.width - x
                                    wrapMode: Text.Wrap
                                    elide: Text.ElideNone
                                    lineHeight: 1.2
                                    font.pixelSize: 16
                                    font.weight: point.modelData.head ? Font.DemiBold : Font.Normal
                                    textFormat: Text.PlainText
                                    text: point.modelData.text
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
