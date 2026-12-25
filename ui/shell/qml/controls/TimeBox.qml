import QtQuick
import PiDeck

// Sets the alarm or a timer of any length.
Item {
    id: box

    property bool alarm: false
    property bool shown: false
    // From 1 for Monday.
    property var days: []
    signal closed

    function open(alarm: bool): void {
        box.alarm = alarm;
        name.text = "";
        shown = true;
        opacity = 1;
        const [h, m] = alarm ? Timers.alarm.time.split(":").map(Number) : [0, 15];
        hours.show(h);
        minutes.show(m);
        days = alarm ? Timers.alarm.days : [];
        minutes.forceActiveFocus();
    }
    function close(): void {
        if (!shown)
            return;
        shown = false;
        opacity = 0;
        closed();
    }
    function save(): void {
        if (alarm)
            Timers.alarm = { on: true, time: String(hours.value).padStart(2, "0") + ":" + String(minutes.value).padStart(2, "0"), days: days };
        else
            Timers.start(hours.value * 3600 + minutes.value * 60, name.text.trim());
        close();
    }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.8 }
    MouseArea { anchors.fill: parent; enabled: box.shown; onClicked: box.close() }

    Panel {
        anchors.centerIn: parent
        scale: 0.94 + 0.06 * box.opacity
        width: 520
        height: inside.height + 48
        MouseArea { anchors.fill: parent }
        Column {
            id: inside
            x: 24; y: 22
            width: parent.width - 48
            spacing: 18
            Heading { text: box.alarm ? qsTr("Alarm") : qsTr("Timer"); font.pixelSize: 22 }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 12
                Dial { id: hours; count: 24; label: qsTr("Hours") }
                DeckText {
                    anchors.verticalCenter: parent.verticalCenter
                    text: box.alarm ? ":" : "h"
                    font.family: Theme.display
                    font.weight: Font.Bold
                    font.pixelSize: box.alarm ? 38 : 22
                    color: Theme.quiet
                }
                Dial { id: minutes; count: 60; label: qsTr("Minutes") }
                DeckText { anchors.verticalCenter: parent.verticalCenter; visible: !box.alarm; text: "min"; font.family: Theme.display; font.weight: Font.Bold; font.pixelSize: 22; color: Theme.quiet }
            }
            Row {
                visible: box.alarm
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 6
                Repeater {
                    model: 7
                    DeckButton {
                        id: day
                        required property int index
                        readonly property int number: (Qt.locale().firstDayOfWeek + index + 6) % 7 + 1
                        width: 60; height: 46
                        padding: 4
                        text: Qt.locale().standaloneDayName(number % 7, Locale.ShortFormat).slice(0, 2)
                        selected: box.days.includes(number)
                        onClicked: box.days = selected ? box.days.filter(d => d !== number) : box.days.concat([number]).sort()
                    }
                }
            }
            DeckText {
                visible: box.alarm
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: box.days.length === 0 ? qsTr("Without a day it rings once. The deck has to be switched on.") : qsTr("The deck has to be switched on for it.")
                color: Theme.quiet
                font.pixelSize: 14
                wrapMode: Text.Wrap
            }
            TextField {
                id: name
                visible: !box.alarm
                width: parent.width
                placeholder: qsTr("What for, for example pizza")
                maximumLength: 40
                onAccepted: box.save()
            }
            Row {
                anchors.right: parent.right
                spacing: 10
                DeckButton { height: 50; text: qsTr("Cancel"); onClicked: box.close() }
                DeckButton { height: 50; primary: true; enabled: box.alarm || hours.value + minutes.value > 0; text: box.alarm ? qsTr("Set") : qsTr("Start"); onClicked: box.save() }
            }
        }
    }
}
