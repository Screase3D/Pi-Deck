import QtQuick
import PiDeck

// What the deck does while nobody uses it, and how its lock screen looks.
Column {
    id: rest

    signal pictureRequested(var callback)
    signal lockRequested(var callback)
    readonly property bool lockable: (Desk.alone || Session.simulated) && Session.canLock()

    spacing: 8
    Connections {
        target: Pictures
        function onAdded(name: string): void { Prefs.lockBackground = "own:" + name; }
    }
    BackgroundRow {
        objectName: "lockBackground"
        width: parent.width
        visible: rest.lockable
        label: qsTr("Picture on the lock screen")
        current: Prefs.lockBackground
        first: [{ value: "", label: qsTr("Like the start page"), sign: "=" }]
        onPicked: value => Prefs.lockBackground = value
        onPictureWanted: rest.pictureRequested(url => Pictures.add(url))
    }
    ChoiceRow {
        width: parent.width
        visible: rest.lockable && Prefs.lockBackground.startsWith("own:")
        label: qsTr("Visible part")
        options: [
            { value: 0, label: qsTr("Top") },
            { value: 0.5, label: qsTr("Middle") },
            { value: 1, label: qsTr("Bottom") }
        ]
        current: Prefs.lockCut
        onPicked: value => Prefs.lockCut = value
    }
    ChoiceRow {
        width: parent.width
        label: qsTr("Darken the screen")
        detail: qsTr("The next touch only wakes it up")
        options: [
            { value: 0, label: qsTr("Never") },
            { value: 2, label: qsTr("%1 min").arg(2) },
            { value: 5, label: qsTr("%1 min").arg(5) },
            { value: 10, label: qsTr("%1 min").arg(10) }
        ]
        current: Prefs.dimAfter
        onPicked: value => Prefs.dimAfter = value
    }
    Panel {
        width: parent.width
        height: 148
        enabled: Prefs.dimAfter > 0
        opacity: enabled ? 1 : 0.45
        DeckText { x: 14; y: 10; text: qsTr("While it is dark"); font.pixelSize: 15; font.weight: Font.Medium }
        ListView {
            id: faces
            objectName: "clockFaces"
            anchors { left: parent.left; right: parent.right; margins: 2; bottom: parent.bottom; bottomMargin: 4 }
            height: 110
            leftMargin: 12
            rightMargin: 12
            clip: true
            orientation: ListView.Horizontal
            spacing: 10
            keyNavigationEnabled: false
            cacheBuffer: 2000
            readonly property string current: Prefs.restClock ? Prefs.restStyle : ""
            readonly property date now: new Date()
            model: [
                { value: "", label: qsTr("Nothing") },
                { value: "digital", label: qsTr("Digits") },
                { value: "flip", label: qsTr("Flip clock") },
                { value: "analog", label: qsTr("Hands") },
                { value: "words", label: qsTr("In words") },
                { value: "values", label: qsTr("With readings") }
            ]
            Component.onCompleted: positionViewAtIndex(Math.max(0, model.findIndex(e => e.value === current)), ListView.Contain)
            delegate: PictureTile {
                required property var modelData
                y: 6
                width: 156
                height: 98
                label: modelData.label
                selected: modelData.value === faces.current
                onChosen: {
                    Prefs.restClock = modelData.value !== "";
                    if (modelData.value !== "")
                        Prefs.restStyle = modelData.value;
                }
                Rectangle {
                    x: 5; y: 5
                    width: parent.width - 10; height: 98 - 25 - 11
                    color: "black"
                    ClockFace { anchors { fill: parent; margins: 2 } visible: modelData.value !== ""; kind: modelData.value; now: faces.now }
                }
            }
        }
    }
    ChoiceRow {
        width: parent.width
        visible: Prefs.restClock && Prefs.dimAfter > 0
        label: qsTr("Colour of the clock")
        detail: qsTr("Red keeps the eyes used to the dark")
        options: [
            { value: "accent", label: qsTr("Accent") },
            { value: "white", label: qsTr("White") },
            { value: "red", label: qsTr("Red") }
        ]
        current: Prefs.restTone
        onPicked: value => Prefs.restTone = value
    }
    ChoiceRow {
        width: parent.width
        visible: Prefs.restClock && Prefs.dimAfter > 0
        label: qsTr("Brightness of the clock")
        options: [
            { value: 100, label: qsTr("Bright") },
            { value: 55, label: qsTr("Medium") },
            { value: 25, label: qsTr("Dim") }
        ]
        current: Prefs.restGlow
        onPicked: value => Prefs.restGlow = value
    }
    ChoiceRow {
        width: parent.width
        visible: Desk.alone
        label: qsTr("Switch the screen off")
        detail: qsTr("Also over other programs. A video or a controller keeps it on")
        options: [
            { value: 0, label: qsTr("Never") },
            { value: 5, label: qsTr("%1 min").arg(5) },
            { value: 15, label: qsTr("%1 min").arg(15) },
            { value: 30, label: qsTr("%1 min").arg(30) }
        ]
        current: Prefs.offAfter
        onPicked: value => Prefs.offAfter = value
    }
    SwitchRow {
        width: parent.width
        visible: rest.lockable
        label: qsTr("Lock with the screen off")
        detail: qsTr("Then the deck asks for your password. Super + L locks it at once.")
        on: Prefs.lockAsleep
        onToggled: on ? Prefs.lockAsleep = false : rest.lockRequested(() => Prefs.lockAsleep = true)
    }
}
