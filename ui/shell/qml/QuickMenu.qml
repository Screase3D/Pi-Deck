import QtQuick
import PiDeck

// Slides in from the right on every page.
Item {
    id: menu

    signal closed
    signal confirmRequested(string title, string text, string action, var callback)
    readonly property var presets: Daemon.settings.presets ?? {}
    readonly property var fan: Daemon.settings.config?.fan ?? {}

    function open(): void {
        visible = true;
        profile.focusCurrent();
    }
    function close(): void {
        visible = false;
        closed();
    }

    visible: false

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.72 }
    MouseArea { anchors.fill: parent; onClicked: menu.close() }

    Panel {
        anchors { top: parent.top; bottom: parent.bottom; right: parent.right; margins: 12 }
        width: 360
        MouseArea { anchors.fill: parent }

        Column {
            x: 20; y: 18
            width: parent.width - 40
            spacing: 12

            Item {
                width: parent.width
                height: 40
                Heading { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Quick menu"); font.pixelSize: 22 }
                DeckText {
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    text: Fmt.temperature(Daemon.snapshot.temp_c) + "  " + Fmt.watts(Daemon.snapshot.power?.total_w)
                    font.family: Theme.display
                    color: Theme.quiet
                    font.pixelSize: 15
                }
            }
            DeckText { text: qsTr("Profile"); color: Theme.quiet; font.pixelSize: 15 }
            ProfilePicker { id: profile; width: parent.width; padding: 0; buttonHeight: 56 }
            Item { width: 1; height: 2 }
            SwitchRow {
                width: parent.width
                height: 56
                enabled: Daemon.connected && (Daemon.machine.has_fan ?? false)
                label: qsTr("Extra cooling")
                on: menu.fan.mode === "custom" && Fmt.sameCurve(menu.fan.curve, menu.presets.cool)
                onToggled: Daemon.change("fan", on ? { mode: "follow-profile" } : { mode: "custom", curve: menu.presets.cool })
            }
        }
        Column {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 20 }
            spacing: 8
            DeckButton {
                width: parent.width
                height: 56
                text: qsTr("To the desktop")
                onClicked: Session.quit()
            }
            Row {
                width: parent.width
                spacing: 8
                DeckButton {
                    width: (parent.width - 8) / 2
                    height: 56
                    text: qsTr("Restart")
                    onClicked: {
                        menu.close();
                        menu.confirmRequested(qsTr("Restart the deck?"), qsTr("Open programs are closed."), qsTr("Restart"), () => Session.reboot());
                    }
                }
                DeckButton {
                    width: (parent.width - 8) / 2
                    height: 56
                    text: qsTr("Switch off")
                    onClicked: {
                        menu.close();
                        menu.confirmRequested(qsTr("Switch off the deck?"), qsTr("Open programs are closed. Wait until the screen is dark before you unplug it."), qsTr("Switch off"), () => Session.powerOff());
                    }
                }
            }
            DeckButton {
                width: parent.width
                height: 56
                text: qsTr("Close menu")
                onClicked: menu.close()
            }
        }
    }
}
