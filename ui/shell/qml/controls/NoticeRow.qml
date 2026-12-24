import QtQuick
import PiDeck

// A message of a program in the quick menu.
Rectangle {
    id: row

    // Entry of `Desk.notices`.
    property var notice: ({})
    readonly property var program: {
        Programs.list;
        return Programs.of(notice.program ?? "", notice.app ?? "");
    }
    signal chosen
    signal dropped

    implicitHeight: Math.max(64, words.height + 24)
    radius: Theme.radius
    color: Theme.surface
    border.color: notice.critical ? Theme.error : Theme.line
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: (notice.title ?? "") + ", " + (notice.text ?? "")
    Keys.onPressed: event => {
        if (event.isAutoRepeat)
            return;
        if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key)) {
            event.accepted = true;
            row.chosen();
        } else if (event.key === Qt.Key_Delete) {
            event.accepted = true;
            row.dropped();
        }
    }

    ProgramIcon {
        id: icon
        anchors { left: parent.left; leftMargin: 14; top: parent.top; topMargin: 14 }
        width: 36; height: 36
        program: row.program
        ink: Theme.text
        name: row.notice.app ?? ""
    }
    Column {
        id: words
        anchors { left: icon.right; leftMargin: 12; right: drop.left; rightMargin: 8; top: parent.top; topMargin: 11 }
        spacing: 2
        DeckText { width: parent.width; text: row.notice.title ?? ""; font.pixelSize: 15; font.weight: Font.DemiBold }
        DeckText {
            width: parent.width
            visible: text !== ""
            text: row.notice.text ?? ""
            color: Theme.quiet
            font.pixelSize: 14
            wrapMode: Text.Wrap
            maximumLineCount: 3
        }
        DeckText {
            width: parent.width
            text: (row.program.name ?? row.notice.app ?? "") + " · " + Fmt.moment(row.notice.time)
            color: Theme.quiet
            font.pixelSize: 13
        }
    }
    Item {
        anchors { left: parent.left; right: drop.left; top: parent.top; bottom: parent.bottom }
        Tap { onHit: row.chosen() }
    }
    DeckButton {
        id: drop
        anchors { right: parent.right; rightMargin: 10; top: parent.top; topMargin: 10 }
        width: 44; height: 44
        padding: 0
        icon: "close"
        color: "transparent"
        border.width: 0
        Accessible.name: qsTr("Remove this message")
        onClicked: row.dropped()
    }
}
