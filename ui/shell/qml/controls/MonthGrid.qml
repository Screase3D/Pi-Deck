import QtQuick
import PiDeck

// A month to look at. The arrows or a swipe lead to others.
Item {
    id: month

    // Any day of the month that is shown.
    property date shown: new Date()
    property date today: new Date()
    readonly property int first: Qt.locale().firstDayOfWeek
    readonly property bool current: shown.getFullYear() === today.getFullYear() && shown.getMonth() === today.getMonth()
    function turn(by: int): void { shown = new Date(shown.getFullYear(), shown.getMonth() + by, 1); }
    // The day in the upper left corner.
    readonly property date start: {
        const one = new Date(shown.getFullYear(), shown.getMonth(), 1);
        return new Date(one.getFullYear(), one.getMonth(), 1 - (one.getDay() - first + 7) % 7);
    }
    // Counted like everywhere in Europe: the Thursday of a line decides.
    function week(line: date): int {
        const thursday = new Date(line.getFullYear(), line.getMonth(), line.getDate() + (4 - line.getDay() + 7) % 7);
        const january = new Date(thursday.getFullYear(), 0, 4);
        return 1 + Math.round(((thursday - january) / 86400000 - 3 + (january.getDay() + 6) % 7) / 7);
    }

    implicitHeight: 48 + 28 + 6 * 40
    Item {
        id: head
        width: parent.width
        height: 44
        Heading {
            anchors { left: parent.left; verticalCenter: parent.verticalCenter }
            text: Qt.locale().standaloneMonthName(month.shown.getMonth()) + " " + month.shown.getFullYear()
            font.pixelSize: 19
            Tap { margin: 8; onHit: month.shown = month.today }
        }
        Row {
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            spacing: 6
            DeckButton { width: 44; height: 40; padding: 0; icon: "back"; Accessible.name: qsTr("Month before"); onClicked: month.turn(-1) }
            DeckButton { width: 44; height: 40; padding: 0; icon: "forward"; Accessible.name: qsTr("Month after"); onClicked: month.turn(1) }
        }
    }
    Grid {
        id: grid
        anchors { left: parent.left; right: parent.right; top: head.bottom; topMargin: 4 }
        columns: 8
        readonly property real side: 30
        readonly property real cell: (width - side) / 7
        Repeater {
            model: 8
            DeckText {
                required property int index
                width: index === 0 ? grid.side : grid.cell
                height: 28
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                text: index === 0 ? "" : Qt.locale().standaloneDayName((month.first + index - 1) % 7, Locale.ShortFormat).slice(0, 2)
                color: Theme.quiet
                font.pixelSize: 13
            }
        }
        Repeater {
            model: 48
            Item {
                id: cell
                required property int index
                readonly property int place: index % 8
                readonly property date day: new Date(month.start.getFullYear(), month.start.getMonth(), month.start.getDate() + Math.floor(index / 8) * 7 + Math.max(0, place - 1))
                readonly property bool inside: day.getMonth() === month.shown.getMonth()
                readonly property bool now: place > 0 && day.toDateString() === month.today.toDateString()
                width: place === 0 ? grid.side : grid.cell
                height: 38
                Rectangle {
                    anchors.centerIn: parent
                    visible: cell.now
                    width: 36; height: 36; radius: 18
                    color: Theme.accent
                }
                DeckText {
                    anchors.centerIn: parent
                    text: cell.place === 0 ? month.week(cell.day) : cell.day.getDate()
                    color: cell.now ? Theme.accentText : cell.place === 0 ? Theme.quiet : Theme.text
                    opacity: cell.place === 0 ? 0.6 : cell.inside ? 1 : 0.35
                    font.family: Theme.display
                    font.weight: cell.now ? Font.Bold : Font.Medium
                    font.pixelSize: cell.place === 0 ? 11 : 16
                }
            }
        }
    }
    DragHandler {
        target: null
        yAxis.enabled: false
        onActiveChanged: if (!active && Math.abs(centroid.position.x - centroid.pressPosition.x) > 60) month.turn(centroid.position.x < centroid.pressPosition.x ? 1 : -1)
    }
}
