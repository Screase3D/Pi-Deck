import QtQuick
import PiDeck

Rectangle {
    id: header

    // List of `id` and `label`. Those with an `icon` are at the right.
    property var tabs: []
    readonly property var named: tabs.filter(t => !t.icon)
    property string current
    // Colours of the picture below, nothing without one.
    property var picture: null
    readonly property var ink: picture ? picture : Theme.now
    signal opened(string id)
    signal updateRequested
    signal menuRequested
    signal todayRequested
    signal searchRequested

    height: 60
    Behavior on color { ColorAnimation { duration: Theme.normal } }
    color: Qt.rgba(ink.ground.r, ink.ground.g, ink.ground.b, picture ? 0.78 : 1)

    DeckText {
        id: brand
        anchors { left: parent.left; leftMargin: Theme.margin; verticalCenter: parent.verticalCenter }
        textFormat: Text.StyledText
        color: header.ink.text
        text: "PI<font color=\"" + header.ink.accent + "\">//</font>DECK"
        font.family: Theme.display
        font.weight: Font.ExtraBold
        font.pixelSize: 22
        font.letterSpacing: -0.5
        Accessible.ignored: true
    }
    Row {
        id: nav
        anchors { left: brand.right; leftMargin: 18; top: parent.top; bottom: parent.bottom }
        Repeater {
            id: tabItems
            model: header.named
            Item {
                id: tab
                required property var modelData
                readonly property bool active: modelData.id === header.current
                objectName: "tab-" + modelData.id
                width: label.implicitWidth + 24
                height: nav.height
                activeFocusOnTab: true
                readonly property int focusMargin: -7
                readonly property int radius: 10
                Accessible.role: Accessible.PageTab
                Accessible.name: modelData.label
                Accessible.selected: active
                Keys.onReturnPressed: header.opened(modelData.id)
                Keys.onEnterPressed: header.opened(modelData.id)

                DeckText {
                    id: label
                    anchors.centerIn: parent
                    text: tab.modelData.label
                    color: tab.active ? header.ink.text : header.ink.quiet
                    Behavior on color { ColorAnimation { duration: Theme.normal } }
                    font.family: Theme.display
                    font.weight: Font.Medium
                    font.pixelSize: 15
                }
                Tap { onHit: header.opened(tab.modelData.id) }
            }
        }
    }
    // One mark that slides from tab to tab.
    Rectangle {
        readonly property Item tab: {
            const at = header.named.findIndex(t => t.id === header.current);
            return at >= 0 && tabItems.count > at ? tabItems.itemAt(at) : null;
        }
        visible: !!tab
        x: nav.x + (tab?.x ?? 0)
        anchors.bottom: parent.bottom
        width: tab?.width ?? 0
        height: 3
        color: header.ink.accent
        Behavior on x { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }
        Behavior on width { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }
    }
    Row {
        anchors { right: parent.right; rightMargin: Theme.margin; verticalCenter: parent.verticalCenter }
        spacing: 14
        DeckButton {
            id: update
            anchors.verticalCenter: parent.verticalCenter
            height: 40
            width: 40
            padding: 0
            icon: "download"
            visible: !!Daemon.update.offered && Daemon.update.phase === "idle"
            Accessible.name: qsTr("Update %1").arg(Daemon.update.offered?.version ?? "")
            onClicked: header.updateRequested()
        }
        // Messages nobody has seen yet.
        Item {
            anchors.verticalCenter: parent.verticalCenter
            width: 24; height: 24
            id: bell
            visible: Desk.unread > 0
            Glyph { anchors.centerIn: parent; name: "bell"; tone: header.ink.text; size: 21 }
            Rectangle { x: 15; y: 1; width: 8; height: 8; radius: 4; color: header.ink.accent }
            Tap { margin: 10; onHit: header.menuRequested() }
        }
        SignalIcon {
            anchors.verticalCenter: parent.verticalCenter
            ink: header.ink
            // Everything goes through a tunnel.
            Glyph { x: 11; y: 9; visible: Tunnels.on; name: "lock"; tone: header.ink.accent; size: 13 }
        }
        DeckText {
            anchors.verticalCenter: parent.verticalCenter
            // Gives way to what is more important.
            visible: !update.visible && !bell.visible && !watch.counts || !Daemon.connected
            text: {
                const now = Daemon.snapshot;
                if (!Daemon.connected)
                    return qsTr("No service");
                switch (Prefs.headline) {
                case "power": return Fmt.watts(now.power?.total_w);
                case "clock": return Fmt.clock(now.cpu?.mhz);
                case "fan": return Fmt.percent(now.fan?.percent);
                }
                return Fmt.temperature(now.temp_c);
            }
            color: Daemon.connected ? header.ink.text : header.ink.errorText
            font.family: Theme.display
            font.weight: Font.Medium
            font.pixelSize: 15
        }
        // Leads to the day, the weather and the timers.
        Row {
            id: watch
            objectName: "clockButton"
            readonly property bool counts: Timers.list.length > 0
            property int rest: 0
            readonly property int focusMargin: 6
            readonly property int radius: 8
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6
            activeFocusOnTab: true
            Accessible.role: Accessible.Button
            Accessible.name: time.text
            Accessible.description: qsTr("Day, weather and timers")
            Keys.onReturnPressed: header.todayRequested()
            Keys.onEnterPressed: header.todayRequested()
            Glyph {
                anchors.verticalCenter: parent.verticalCenter
                visible: watch.counts || Timers.alarm.on
                name: watch.counts ? "timer" : "alarm"
                tone: header.ink.accent
                size: 18
            }
            DeckText {
                anchors.verticalCenter: parent.verticalCenter
                visible: watch.counts
                rightPadding: 8
                text: Fmt.countdown(watch.rest)
                color: header.ink.accent
                font.family: Theme.display
                font.weight: Font.Bold
                font.pixelSize: 15
            }
            DeckText {
                id: time
                anchors.verticalCenter: parent.verticalCenter
                property string hour
                text: hour
                color: header.ink.text
                font.family: Theme.display
                font.weight: Font.Bold
                font.pixelSize: 15
            }
            Timer {
                interval: 1000
                running: true
                repeat: true
                triggeredOnStart: true
                onTriggered: {
                    const now = new Date();
                    time.hour = Qt.formatTime(now, "hh:mm");
                    if (watch.counts)
                        watch.rest = Math.max(0, Math.ceil((Timers.list[0].ends - now.getTime()) / 1000));
                }
            }
            onCountsChanged: if (counts) rest = Math.max(0, Math.ceil((Timers.list[0].ends - Date.now()) / 1000))
            Tap { margin: 10; onHit: header.todayRequested() }
        }
        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2
            Item {
                objectName: "searchButton"
                anchors.verticalCenter: parent.verticalCenter
                width: 40; height: 40
                readonly property int focusMargin: -2
                readonly property int radius: 10
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Search")
                Keys.onReturnPressed: header.searchRequested()
                Keys.onEnterPressed: header.searchRequested()
                Glyph { anchors.centerIn: parent; name: "search"; tone: header.ink.quiet; size: 22 }
                Tap { onHit: header.searchRequested() }
            }
            Repeater {
                model: header.tabs.filter(t => t.icon)
                Item {
                    id: sign
                    required property var modelData
                    readonly property bool active: modelData.id === header.current
                    readonly property int focusMargin: -2
                    readonly property int radius: 10
                    anchors.verticalCenter: parent.verticalCenter
                    width: 40; height: 40
                    activeFocusOnTab: true
                    Accessible.role: Accessible.PageTab
                    Accessible.name: modelData.label
                    Accessible.selected: active
                    Keys.onReturnPressed: header.opened(modelData.id)
                    Keys.onEnterPressed: header.opened(modelData.id)
                    Glyph { anchors.centerIn: parent; name: sign.modelData.icon; tone: sign.active ? header.ink.accent : header.ink.quiet; size: 22 }
                    Rectangle { x: 27; y: 7; width: 8; height: 8; radius: 4; color: header.ink.accent; visible: sign.modelData.mark ?? false }
                    Tap { onHit: header.opened(sign.modelData.id) }
                }
            }
        }
    }
}
