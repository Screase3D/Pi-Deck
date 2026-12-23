import QtQuick
import PiDeck

// One line of text.
Rectangle {
    id: field

    property alias text: input.text
    property alias maximumLength: input.maximumLength
    readonly property alias input: input
    property string placeholder
    property bool secret: false
    property bool shownAnyway: false
    signal accepted
    signal edited

    implicitHeight: 52
    radius: Theme.buttonRadius
    color: Theme.surface
    border.color: input.activeFocus ? Theme.accent : Theme.line
    clip: true

    TextInput {
        id: input
        anchors { left: parent.left; leftMargin: 16; right: eye.visible ? eye.left : parent.right; rightMargin: 12; top: parent.top; bottom: parent.bottom }
        verticalAlignment: TextInput.AlignVCenter
        color: Theme.text
        selectionColor: Theme.accent
        selectedTextColor: Theme.accentText
        font.family: Theme.body
        font.pixelSize: 16
        maximumLength: 200
        clip: true
        activeFocusOnTab: true
        echoMode: field.secret && !field.shownAnyway ? TextInput.Password : TextInput.Normal
        inputMethodHints: field.secret ? Qt.ImhSensitiveData | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase : Qt.ImhNone
        readonly property Item focusTarget: field
        Accessible.name: field.placeholder
        Accessible.passwordEdit: field.secret
        onAccepted: field.accepted()
        onTextEdited: field.edited()
    }
    DeckText {
        anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter }
        visible: input.text === "" && !input.preeditText
        text: field.placeholder
        color: Theme.quiet
    }
    DeckText {
        id: eye
        anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
        visible: field.secret && input.text !== ""
        text: field.shownAnyway ? qsTr("Hide") : qsTr("Show")
        color: Theme.accent
        font.pixelSize: 15
        font.weight: Font.DemiBold
        Tap { margin: 12; onHit: field.shownAnyway = !field.shownAnyway }
    }
}
