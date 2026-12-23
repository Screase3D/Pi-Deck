import QtQuick
import PiDeck

Item {
    id: stepper

    property string label
    property string value
    property bool canLess: true
    property bool canMore: true
    signal less
    signal more

    implicitHeight: 52
    opacity: enabled ? 1 : 0.45

    Column {
        anchors { left: parent.left; right: buttons.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
        spacing: 2
        DeckText {
            width: parent.width
            text: stepper.label
            color: Theme.quiet
            font.pixelSize: 15
        }
        Heading { text: stepper.value }
    }
    Row {
        id: buttons
        anchors { right: parent.right; verticalCenter: parent.verticalCenter }
        spacing: Theme.buttonGap
        DeckButton {
            width: 52; height: 52
            text: "−"
            fontSize: 24
            enabled: stepper.canLess
            Accessible.name: qsTr("%1: less").arg(stepper.label)
            onClicked: stepper.less()
        }
        DeckButton {
            width: 52; height: 52
            text: "+"
            fontSize: 24
            enabled: stepper.canMore
            Accessible.name: qsTr("%1: more").arg(stepper.label)
            onClicked: stepper.more()
        }
    }
}
