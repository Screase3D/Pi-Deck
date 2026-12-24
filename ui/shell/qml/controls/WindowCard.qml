import QtQuick
import PiDeck

// An open program in the quick menu.
Rectangle {
    id: card

    // Entry of `Desk.windows`.
    property var window: ({})
    readonly property var program: {
        Programs.list;
        return Programs.of(window.program ?? "", window.app ?? "");
    }
    readonly property string name: game?.title ?? program.name ?? window.app ?? ""
    // The game this window belongs to, see `Games.running`.
    property var game: null
    // It waits until it is in front again.
    property bool paused: false
    signal chosen
    signal closeRequested

    implicitHeight: 76
    radius: Theme.radius
    color: Theme.surface
    border.color: Theme.line
    activeFocusOnTab: true
    scale: tap.down ? 0.98 : 1
    Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }

    Accessible.role: Accessible.Button
    Accessible.name: name
    Accessible.onPressAction: card.chosen()
    Keys.onPressed: event => {
        if (event.isAutoRepeat)
            return;
        if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key)) {
            event.accepted = true;
            card.chosen();
        } else if (event.key === Qt.Key_Delete) {
            event.accepted = true;
            card.closeRequested();
        }
    }

    ProgramIcon {
        id: icon
        anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter }
        width: 48; height: 48
        program: card.program
        ink: Theme.text
        name: card.name
    }
    Column {
        anchors { left: icon.right; leftMargin: 14; right: end.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
        spacing: 2
        DeckText { width: parent.width; text: card.name; font.weight: Font.DemiBold }
        DeckText {
            width: parent.width
            visible: text !== "" && text !== card.name
            text: card.paused ? qsTr("Paused") : card.game ? qsTr("Runs") : card.window.title ?? ""
            color: Theme.quiet
            font.pixelSize: 14
        }
    }
    // Ends before the button, which would count for both otherwise.
    Item {
        anchors { left: parent.left; right: end.left; top: parent.top; bottom: parent.bottom }
        Tap { id: tap; onHit: card.chosen() }
    }
    DeckButton {
        id: end
        anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
        width: 48; height: 48
        padding: 0
        text: "×"
        fontSize: 24
        Accessible.name: qsTr("Close %1").arg(card.name)
        onClicked: card.closeRequested()
    }
}
