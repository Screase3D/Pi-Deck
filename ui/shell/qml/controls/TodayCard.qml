import QtQuick
import PiDeck

// The day and the weather in a few lines, for the start page.
Column {
    id: card

    property var ink: Theme.now
    signal chosen
    spacing: 12

    Component.onCompleted: Weather.refresh()
    Timer { interval: 60000; repeat: true; running: card.visible; triggeredOnStart: true; onTriggered: { card.now = new Date(); Weather.refresh(); } }
    property date now: new Date()

    Item {
        width: parent.width
        height: 56
        DeckText {
            id: number
            text: card.now.getDate()
            font.family: Theme.display
            font.weight: Font.ExtraBold
            font.pixelSize: 46
            font.letterSpacing: -2
            anchors.verticalCenter: parent.verticalCenter
        }
        Column {
            anchors { left: number.right; leftMargin: 14; right: degrees.visible ? sign.left : parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
            spacing: 1
            DeckText { width: parent.width; text: Qt.locale().standaloneDayName(card.now.getDay()); font.weight: Font.DemiBold }
            DeckText { width: parent.width; text: Qt.locale().standaloneMonthName(card.now.getMonth()); color: Theme.quiet; font.pixelSize: 14 }
        }
        WeatherIcon {
            id: sign
            anchors { right: degrees.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
            visible: degrees.visible
            code: Weather.now.code ?? 0
            day: Weather.now.day ?? true
            size: 34
            tone: Theme.accent
        }
        DeckText {
            id: degrees
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            visible: Weather.now.temp !== undefined
            text: Math.round(Weather.now.temp ?? 0) + "°"
            font.family: Theme.display
            font.weight: Font.Bold
            font.pixelSize: 28
        }
    }
    Row {
        width: parent.width
        visible: Weather.days.length > 3
        Repeater {
            model: 4
            Column {
                id: day
                required property int index
                readonly property var it: Weather.days[index] ?? ({})
                width: card.width / 4
                spacing: 2
                DeckText {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    text: day.index === 0 ? qsTr("Today") : day.it.date ? Qt.locale().standaloneDayName(new Date(day.it.date).getDay(), Locale.ShortFormat) : ""
                    color: Theme.quiet
                    font.pixelSize: 12
                }
                WeatherIcon { anchors.horizontalCenter: parent.horizontalCenter; code: day.it.code ?? 0; size: 24; tone: Theme.text }
                DeckText {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    text: Math.round(day.it.high ?? 0) + "° " + Math.round(day.it.low ?? 0) + "°"
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                }
            }
        }
    }
    DeckText {
        width: parent.width
        visible: !Weather.place.name
        text: qsTr("Tap for weather, calendar and timers")
        color: Theme.quiet
        font.pixelSize: 14
        wrapMode: Text.Wrap
    }
    DeckText {
        width: parent.width
        visible: Timers.alarmAt > 0
        text: visible ? qsTr("Alarm %1").arg(Fmt.soon(Timers.alarmAt)) : ""
        color: Theme.accent
        font.pixelSize: 14
        font.weight: Font.DemiBold
    }
}
