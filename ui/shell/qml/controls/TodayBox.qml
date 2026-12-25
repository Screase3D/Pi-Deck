import QtQuick
import PiDeck

// Behind the clock: the day, the weather, the month, timers and the alarm.
Item {
    id: box

    property bool shown: false
    // The window the user came from, 0 without one.
    property int origin: 0
    signal closed
    signal placeWanted
    signal alarmWanted
    signal lengthWanted

    function open(): void {
        month.today = new Date();
        month.shown = new Date();
        shown = true;
        opacity = 1;
        Weather.refresh();
        first.forceActiveFocus();
    }
    function close(): void {
        if (!shown)
            return;
        shown = false;
        opacity = 0;
        const back = origin;
        origin = 0;
        closed();
        if (back)
            Desk.activate(back);
    }

    property date now: new Date()
    Timer {
        interval: 500
        repeat: true
        running: box.shown
        triggeredOnStart: true
        onTriggered: box.now = new Date()
    }
    Timer { interval: 60000; repeat: true; running: box.shown; onTriggered: Weather.refresh() }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.88 }
    MouseArea { anchors.fill: parent; enabled: box.shown; onClicked: box.close() }

    Panel {
        anchors.centerIn: parent
        scale: 0.96 + 0.04 * box.opacity
        width: Math.min(960, box.width - 32)
        height: 548
        MouseArea { anchors.fill: parent }

        Item {
            id: left
            x: 28; y: 18
            width: (parent.width - 84) / 2
            height: parent.height - 36
            DeckText {
                id: clock
                text: Qt.formatTime(box.now, "hh:mm")
                font.family: Theme.display
                font.weight: Font.ExtraBold
                font.pixelSize: 64
                font.letterSpacing: -2
            }
            DeckText {
                id: date
                anchors { left: clock.left; leftMargin: 2; top: clock.bottom; topMargin: -4 }
                text: box.now.toLocaleDateString(Qt.locale(), Locale.LongFormat)
                color: Theme.quiet
                font.pixelSize: 17
            }

            Item {
                id: weather
                anchors { left: parent.left; right: parent.right; top: date.bottom; topMargin: 18 }
                height: 172
                visible: !!Weather.place.name
                WeatherIcon {
                    id: sign
                    visible: Weather.now.temp !== undefined
                    code: Weather.now.code ?? 0
                    day: Weather.now.day ?? true
                    size: 52
                    tone: Theme.accent
                }
                DeckText {
                    id: degrees
                    anchors { left: sign.right; leftMargin: 14; verticalCenter: sign.verticalCenter }
                    text: Weather.now.temp !== undefined ? Math.round(Weather.now.temp) + "°" : Fmt.none
                    font.family: Theme.display
                    font.weight: Font.ExtraBold
                    font.pixelSize: 38
                }
                Column {
                    anchors { left: degrees.right; leftMargin: 16; right: move.left; rightMargin: 8; verticalCenter: sign.verticalCenter }
                    spacing: 2
                    DeckText { width: parent.width; text: Weather.place.name ?? ""; font.weight: Font.DemiBold }
                    DeckText {
                        width: parent.width
                        text: Weather.now.temp === undefined ? (Weather.offline ? qsTr("The weather service cannot be reached") : qsTr("One moment …")) : Fmt.weather(Weather.now.code)
                        color: Theme.quiet
                        font.pixelSize: 14
                    }
                    Tap { margin: 8; onHit: box.placeWanted() }
                }
                DeckButton {
                    id: move
                    objectName: "placeButton"
                    anchors { right: parent.right; verticalCenter: sign.verticalCenter }
                    width: 44; height: 44
                    padding: 0
                    icon: "edit"
                    Accessible.name: qsTr("Another place")
                    onClicked: box.placeWanted()
                }
                // The licence of the data asks for it.
                DeckText {
                    anchors { left: parent.left; leftMargin: 2; top: daysRow.bottom; topMargin: 10 }
                    visible: Weather.days.length > 0
                    text: qsTr("Weather data by Open-Meteo.com, CC BY 4.0")
                    color: Theme.quiet
                    opacity: 0.7
                    font.pixelSize: 11
                }
                Row {
                    id: daysRow
                    anchors { left: parent.left; right: parent.right; top: sign.bottom; topMargin: 14 }
                    Repeater {
                        model: Math.min(5, Weather.days.length)
                        Column {
                            id: day
                            required property int index
                            readonly property var it: Weather.days[index] ?? ({})
                            width: weather.width / 5
                            spacing: 3
                            DeckText {
                                width: parent.width
                                horizontalAlignment: Text.AlignHCenter
                                text: day.index === 0 ? qsTr("Today") : Qt.locale().standaloneDayName(new Date(day.it.date).getDay(), Locale.ShortFormat)
                                color: Theme.quiet
                                font.pixelSize: 13
                            }
                            WeatherIcon { anchors.horizontalCenter: parent.horizontalCenter; code: day.it.code ?? 0; size: 26; tone: Theme.text }
                            DeckText {
                                width: parent.width
                                horizontalAlignment: Text.AlignHCenter
                                text: Math.round(day.it.high ?? 0) + "° " + Math.round(day.it.low ?? 0) + "°"
                                font.pixelSize: 14
                                font.weight: Font.DemiBold
                            }
                            DeckText {
                                width: parent.width
                                horizontalAlignment: Text.AlignHCenter
                                text: Fmt.percent(day.it.rain)
                                color: (day.it.rain ?? 0) >= 50 ? Theme.accent : Theme.quiet
                                font.pixelSize: 12
                            }
                        }
                    }
                }
            }
            Column {
                anchors { left: parent.left; right: parent.right; top: date.bottom; topMargin: 26 }
                visible: !weather.visible
                spacing: 12
                DeckText {
                    width: parent.width
                    text: qsTr("Pi-Deck can show the weather here. Only the rough position of the place you choose goes to open-meteo.com.")
                    color: Theme.quiet
                    wrapMode: Text.Wrap
                    elide: Text.ElideNone
                    lineHeight: 1.25
                }
                DeckButton { icon: "weather-cloudy"; text: qsTr("Choose a place"); onClicked: box.placeWanted() }
            }

            Rectangle {
                id: alarm
                anchors { left: parent.left; right: parent.right; bottom: off.visible ? off.top : parent.bottom; bottomMargin: off.visible ? 8 : 0 }
                height: 62
                radius: Theme.buttonRadius
                color: Theme.raised
                border.color: Theme.line
                Glyph { id: bell; anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter } name: "alarm"; size: 26; tone: Timers.alarm.on ? Theme.accent : Theme.quiet }
                DeckText {
                    id: ringTime
                    anchors { left: bell.right; leftMargin: 14; verticalCenter: parent.verticalCenter }
                    text: Timers.alarm.time
                    color: Timers.alarm.on ? Theme.text : Theme.quiet
                    font.family: Theme.display
                    font.weight: Font.Bold
                    font.pixelSize: 24
                }
                DeckText {
                    anchors { left: ringTime.right; leftMargin: 14; right: change.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                    text: Timers.alarm.on ? Fmt.days(Timers.alarm.days) : qsTr("Alarm")
                    color: Theme.quiet
                    font.pixelSize: 14
                }
                DeckButton {
                    id: change
                    anchors { right: flip.left; rightMargin: 6; verticalCenter: parent.verticalCenter }
                    width: 44; height: 44
                    padding: 0
                    icon: "edit"
                    Accessible.name: qsTr("Set the alarm")
                    onClicked: box.alarmWanted()
                }
                DeckButton {
                    id: flip
                    anchors { right: parent.right; rightMargin: 9; verticalCenter: parent.verticalCenter }
                    height: 44
                    width: 64
                    padding: 8
                    selected: Timers.alarm.on
                    text: Timers.alarm.on ? qsTr("On") : qsTr("Off")
                    onClicked: Timers.alarm = Object.assign({}, Timers.alarm, { on: !Timers.alarm.on })
                }
            }
            Rectangle {
                id: off
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                visible: Timers.offAt > 0
                height: 50
                radius: Theme.buttonRadius
                color: Theme.raised
                border.color: Theme.line
                DeckText {
                    anchors { left: parent.left; leftMargin: 14; right: stay.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                    text: qsTr("Switches off in %1").arg(Fmt.countdown(Math.max(0, (Timers.offAt - box.now.getTime()) / 1000)))
                }
                DeckButton { id: stay; anchors { right: parent.right; rightMargin: 5; verticalCenter: parent.verticalCenter } height: 40; text: qsTr("Stay on"); onClicked: Timers.switchOffIn(0) }
            }
        }

        Rectangle { x: left.x + left.width + 14; y: 24; width: 1; height: parent.height - 48; color: Theme.line }

        Item {
            x: left.x + left.width + 28; y: 14
            width: left.width
            height: parent.height - 28
            MonthGrid { id: month; width: parent.width }
            Item {
                id: timers
                anchors { left: parent.left; right: parent.right; top: month.bottom; topMargin: 12; bottom: parent.bottom }
                Row {
                    id: quick
                    anchors { left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 4 }
                    spacing: 6
                    Glyph { anchors.verticalCenter: parent.verticalCenter; name: "timer"; size: 26; tone: Theme.quiet }
                    Item { width: 2; height: 1 }
                    Repeater {
                        id: lengths
                        model: [5, 10, 20, 30]
                        DeckButton {
                            required property int modelData
                            width: (quick.width - 26 - 2 - 6 * quick.spacing) / 5
                            height: 46
                            padding: 4
                            text: modelData + " min"
                            fontSize: 14
                            Accessible.name: qsTr("Timer for %1 minutes").arg(modelData)
                            onClicked: Timers.start(modelData * 60, "")
                        }
                    }
                    DeckButton {
                        id: first
                        width: (quick.width - 26 - 2 - 6 * quick.spacing) / 5
                        height: 46
                        padding: 4
                        icon: "edit"
                        Accessible.name: qsTr("Timer of another length")
                        onClicked: box.lengthWanted()
                    }
                }
                ListView {
                    anchors { left: parent.left; right: parent.right; top: parent.top; bottom: quick.top; bottomMargin: 8 }
                    clip: true
                    spacing: 6
                    keyNavigationEnabled: false
                    boundsBehavior: Flickable.StopAtBounds
                    model: Timers.list.length
                    delegate: TimerRow {
                        required property int index
                        width: ListView.view.width
                        timer: Timers.list[index] ?? ({})
                        now: box.now.getTime()
                    }
                }
            }
        }
        DeckButton {
            anchors { left: left.right; leftMargin: -44; top: parent.top; topMargin: 18 }
            width: 44; height: 44
            padding: 0
            icon: "close"
            Accessible.name: qsTr("Close")
            onClicked: box.close()
        }
    }
}
