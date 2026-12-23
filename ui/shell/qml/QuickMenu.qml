import QtQuick
import PiDeck

// Slides in from the right on every page.
Item {
    id: menu

    signal closed
    signal confirmRequested(string title, string text, string action, var callback)
    readonly property var presets: Daemon.settings.presets ?? {}
    readonly property var fan: Daemon.settings.config?.fan ?? {}

    property bool shown: false
    // 0 is out of sight, 1 completely open. Follows the finger while pulling.
    property real progress: 0
    property bool held: false

    function open(): void {
        if (!shown) {
            Audio.refresh();
            Backlight.refresh();
            Network.refresh();
        }
        shown = true;
        progress = 1;
        profile.focusCurrent();
    }
    function close(): void {
        if (!shown && progress === 0)
            return;
        shown = false;
        progress = 0;
        closed();
    }
    function grab(): void { held = true; }
    function pull(distance: real): void { progress = Math.max(0, Math.min(1, distance / sheet.width)); }
    // Decides by speed first, then by how far the sheet has come.
    function release(speed: real): void {
        held = false;
        if (speed > 250 || (progress > 0.4 && speed > -250))
            open();
        else
            close();
    }

    visible: progress > 0
    Behavior on progress {
        enabled: !menu.held
        NumberAnimation { duration: Theme.normal * 1.2; easing.type: Easing.OutCubic }
    }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.72 * menu.progress }
    MouseArea { anchors.fill: parent; enabled: menu.shown; onClicked: menu.close() }

    Panel {
        id: sheet
        anchors { top: parent.top; bottom: parent.bottom; margins: 12 }
        x: parent.width - (width + 12) * menu.progress
        width: 360
        MouseArea { anchors.fill: parent }
        DragHandler {
            target: null
            yAxis.enabled: false
            enabled: menu.shown
            property real begun: 1
            onActiveChanged: {
                if (active) {
                    begun = menu.progress;
                    menu.held = true;
                } else {
                    menu.release(-centroid.velocity.x);
                }
            }
            onActiveTranslationChanged: if (active) menu.progress = Math.max(0, Math.min(1, begun - activeTranslation.x / sheet.width))
        }

        Item {
            id: title
            x: 20; y: 14
            width: parent.width - 40
            height: 44
            Heading { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Quick menu"); font.pixelSize: 22 }
            DeckButton {
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                width: 44; height: 44
                padding: 0
                text: "×"
                fontSize: 24
                Accessible.name: qsTr("Close menu")
                onClicked: menu.close()
            }
        }
        Column {
            anchors { left: title.left; right: title.right; top: title.bottom; topMargin: 12 }
            spacing: 8

            ProfilePicker { id: profile; width: parent.width; padding: 0; buttonHeight: 54 }
            Grid {
                id: tiles
                readonly property real half: (width - spacing) / 2
                width: parent.width
                columns: 2
                spacing: 8
                QuickTile {
                    width: tiles.half
                    enabled: Daemon.connected && (Daemon.machine.has_fan ?? false)
                    label: qsTr("Extra cooling")
                    stateText: qsTr("Fan %1").arg(Fmt.percent(Daemon.snapshot.fan?.percent))
                    on: menu.fan.mode === "custom" && Fmt.sameCurve(menu.fan.curve, menu.presets.cool)
                    onToggled: Daemon.change("fan", on ? { mode: "follow-profile" } : { mode: "custom", curve: menu.presets.cool })
                }
                QuickTile {
                    width: tiles.half
                    label: qsTr("Mute")
                    enabled: Audio.available
                    stateText: !Audio.available ? qsTr("No output") : on ? qsTr("On") : qsTr("Off")
                    on: Audio.muted
                    onToggled: Audio.muted = !Audio.muted
                }
                QuickTile {
                    width: tiles.half
                    label: qsTr("Wi-Fi")
                    enabled: Network.wifiPresent
                    stateText: Network.kind === "wifi" ? Network.name : Network.wifiOn ? qsTr("Not connected") : qsTr("Off")
                    on: Network.wifiOn
                    onToggled: Network.wifiOn = !Network.wifiOn
                }
                QuickTile {
                    width: tiles.half
                    label: qsTr("Bluetooth")
                    enabled: Network.bluetoothPresent
                    stateText: on ? qsTr("On") : qsTr("Off")
                    on: Network.bluetoothOn
                    onToggled: Network.bluetoothOn = !Network.bluetoothOn
                }
            }
            SliderRow {
                width: parent.width
                label: qsTr("Volume")
                enabled: Audio.available
                value: Audio.volume
                text: Audio.available ? Fmt.percent(Audio.volume * 100) : Fmt.none
                onMoved: value => Audio.volume = value
            }
            SliderRow {
                width: parent.width
                label: qsTr("Brightness")
                enabled: Backlight.available
                from: 0.05
                value: Backlight.level
                text: Backlight.available ? Fmt.percent(Backlight.level * 100) : Fmt.none
                onMoved: value => Backlight.level = value
            }
        }
        Column {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 20 }
            spacing: 8
            DeckButton {
                width: parent.width
                height: 52
                text: qsTr("To the desktop")
                onClicked: Session.quit()
            }
            Row {
                width: parent.width
                spacing: 8
                DeckButton {
                    width: (parent.width - 8) / 2
                    height: 52
                    text: qsTr("Restart")
                    onClicked: {
                        menu.close();
                        menu.confirmRequested(qsTr("Restart the deck?"), qsTr("Open programs are closed."), qsTr("Restart"), () => Session.reboot());
                    }
                }
                DeckButton {
                    width: (parent.width - 8) / 2
                    height: 52
                    text: qsTr("Switch off")
                    onClicked: {
                        menu.close();
                        menu.confirmRequested(qsTr("Switch off the deck?"), qsTr("Open programs are closed. Wait until the screen is dark before you unplug it."), qsTr("Switch off"), () => Session.powerOff());
                    }
                }
            }
        }
    }
}
