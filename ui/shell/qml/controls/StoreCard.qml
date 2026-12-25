import QtQuick
import PiDeck

// A program among others that could be installed.
Rectangle {
    id: card

    // See `Store`, or an app of the catalogue made alike.
    property var app: ({})
    // As the system service calls it.
    property string wanted
    property bool installed: false
    // Another one is installed before.
    property bool waiting: false
    readonly property var job: Daemon.appStatus
    readonly property bool working: wanted !== "" && job.app === wanted && job.phase !== undefined && job.phase !== "idle"
    signal activated

    // Something soft behind the first letters, always the same for one program.
    readonly property color tone: {
        const name = String(app.id ?? "");
        let sum = 0;
        for (let i = 0; i < name.length; ++i)
            sum += name.charCodeAt(i);
        return Theme.tones[sum % Theme.tones.length];
    }
    readonly property string mood: installed ? "✓ " + qsTr("Installed") : waiting ? qsTr("Waits for its turn") : ""

    radius: Theme.radius
    color: Theme.surface
    border.color: working ? Theme.accent : Theme.line
    scale: tap.down ? 0.98 : 1
    activeFocusOnTab: true
    Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }
    Behavior on border.color { ColorAnimation { duration: Theme.normal } }

    Accessible.role: Accessible.Button
    Accessible.name: (app.name ?? "") + (mood ? ", " + mood : "")
    Accessible.onPressAction: card.activated()
    Keys.onPressed: event => {
        if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
            event.accepted = true;
            card.activated();
        }
    }

    Rectangle {
        id: sign
        anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
        width: 48; height: 48; radius: 10
        color: icon.plain ? card.tone : "transparent"
        ProgramIcon {
            id: icon
            anchors { fill: parent; margins: plain ? 12 : 0 }
            program: card.app
        }
    }
    Column {
        anchors { left: sign.right; leftMargin: 12; right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
        spacing: 2
        DeckText {
            width: parent.width
            text: card.app.name ?? ""
            font.pixelSize: 16
            font.weight: Font.DemiBold
        }
        DeckText {
            width: parent.width
            text: card.app.about ?? ""
            color: Theme.quiet
            font.pixelSize: 13
            // The line below tells what is going on instead.
            maximumLineCount: card.mood || card.working ? 1 : 2
            wrapMode: card.mood || card.working ? Text.NoWrap : Text.Wrap
            lineHeight: 1.1
        }
        DeckText {
            width: parent.width
            visible: text !== ""
            text: card.working ? (typeof card.job.progress === "number" ? Fmt.unit(card.job.progress, 0, "%") : qsTr("One moment …")) : card.mood
            color: card.working ? Theme.accent : Theme.quiet
            font.pixelSize: 13
            font.weight: Font.DemiBold
        }
    }
    Tap { id: tap; onHit: { card.forceActiveFocus(); card.activated(); } }
}
