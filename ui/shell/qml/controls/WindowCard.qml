import QtQuick
import PiDeck

// An open program in the quick menu, with what was last seen of it.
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
    // The user came from here.
    property bool current: false
    // There is another one it could share the screen with, or already does.
    property bool company: false
    readonly property bool shared: Desk.pair.includes(window.id)
    readonly property bool tiny: window.small ?? false
    signal chosen
    signal closeRequested
    signal besideRequested
    signal fillRequested
    signal smallRequested

    implicitHeight: Math.round(width * 0.5) + 56
    radius: Theme.radius
    color: Theme.surface
    border.color: current ? Theme.accent : Theme.line
    border.width: current ? 2 : 1
    activeFocusOnTab: true
    scale: tap.down ? 0.98 : 1
    Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }

    Accessible.role: Accessible.Button
    Accessible.name: name
    Accessible.description: window.title ?? ""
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

    Item {
        id: view
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 7 }
        height: card.height - 56 - 7
        Rectangle {
            anchors.fill: parent
            visible: !picture.ready
            radius: 6
            color: Theme.tone(card.name)
            ProgramIcon {
                anchors.centerIn: parent
                width: 56; height: 56
                program: card.program
                name: card.name
            }
        }
        RoundPicture {
            id: picture
            anchors.fill: parent
            ground: card.color
            source: Desk.pictures[card.window.id] ?? ""
            // The upper end of a program says more than its middle.
            verticalAlignment: Image.AlignTop
        }
        Rectangle {
            anchors { left: parent.left; bottom: parent.bottom; margins: 8 }
            visible: state.text !== ""
            width: state.implicitWidth + 16; height: 26
            radius: 13
            color: Qt.rgba(0, 0, 0, 0.7)
            DeckText {
                id: state
                anchors.centerIn: parent
                text: (card.window.space ?? Desk.space) !== Desk.space ? qsTr("Workspace %1").arg(card.window.space) : card.tiny ? qsTr("In the corner") : card.paused ? qsTr("Paused") : card.game ? qsTr("Runs") : card.shared ? qsTr("Side by side") : ""
                color: "white"
                font.pixelSize: 13
            }
        }
    }
    ProgramIcon {
        id: icon
        anchors { left: parent.left; leftMargin: 12; verticalCenter: end.verticalCenter }
        width: 26; height: 26
        program: card.program
        ink: Theme.text
        name: card.name
    }
    DeckText {
        anchors { left: icon.right; leftMargin: 10; right: corner.left; rightMargin: 4; verticalCenter: end.verticalCenter }
        text: card.name
        font.pixelSize: 15
        font.weight: Font.DemiBold
    }
    // Ends before the buttons, which would count for both otherwise.
    Item {
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: end.top }
        Tap { id: tap; onHit: card.chosen() }
    }
    Item {
        anchors { left: parent.left; right: corner.left; top: end.top; bottom: parent.bottom }
        Tap { onHit: card.chosen() }
    }
    DeckButton {
        id: beside
        anchors { right: end.left; bottom: parent.bottom; bottomMargin: 4 }
        visible: card.company || card.shared || card.tiny
        width: visible ? 44 : 0; height: 44
        padding: 0
        icon: card.shared || card.tiny ? "fill" : "split"
        color: "transparent"
        border.width: 0
        Accessible.name: card.shared || card.tiny ? qsTr("%1 on the whole screen").arg(card.name) : qsTr("%1 next to the last program").arg(card.name)
        onClicked: card.shared || card.tiny ? card.fillRequested() : card.besideRequested()
    }
    DeckButton {
        id: corner
        anchors { right: beside.left; bottom: parent.bottom; bottomMargin: 4 }
        width: 44; height: 44
        padding: 0
        icon: "small"
        color: "transparent"
        border.width: 0
        Accessible.name: card.tiny ? qsTr("%1 to the next corner").arg(card.name) : qsTr("%1 small in a corner").arg(card.name)
        onClicked: card.smallRequested()
    }
    DeckButton {
        id: end
        anchors { right: parent.right; rightMargin: 4; bottom: parent.bottom; bottomMargin: 4 }
        width: 44; height: 44
        padding: 0
        icon: "close"
        color: "transparent"
        border.width: 0
        Accessible.name: qsTr("Close %1").arg(card.name)
        onClicked: card.closeRequested()
    }
}
