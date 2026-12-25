import QtQuick
import PiDeck

// Tries a controller out and changes what its buttons do.
Item {
    id: box

    property bool shown: false
    // Whose mapping it is, see ControllerMaps. Empty to only try it out.
    property string subject
    property string title
    property string family: "xbox"
    property string selected
    // The next key of the keyboard belongs to the selected button.
    property bool catching: false
    signal closed
    signal pickRequested(string title, var entries, string current, var callback)
    signal menuRequested(string title, string text, var entries, var callback)

    readonly property var map: subject ? ControllerMaps.of(subject) : ControllerMaps.presets.same
    readonly property bool stick: selected.startsWith("stick-")
    readonly property string side: selected === "stick-right" ? "right" : "left"
    readonly property string current: stick ? map[side] ?? "same" : map.buttons[selected] ?? ""

    function open(subject: string, title: string): void {
        box.subject = subject;
        box.title = title;
        family = Controllers.devices[0]?.family ?? "xbox";
        selected = "";
        catching = false;
        Controllers.watching = true;
        shown = true;
        opacity = 1;
        done.forceActiveFocus();
    }
    function close(): void {
        if (catching) {
            catching = false;
            done.forceActiveFocus();
            return;
        }
        if (!shown)
            return;
        shown = false;
        opacity = 0;
        Controllers.watching = false;
        closed();
    }
    function select(place: string): void {
        catching = false;
        selected = place;
    }
    function assign(value: string): void {
        const next = { preset: "own", left: map.left, right: map.right, buttons: Object.assign({}, map.buttons) };
        if (stick)
            next[side] = value;
        else if (value)
            next.buttons[selected] = value;
        else
            delete next.buttons[selected];
        ControllerMaps.set(subject, next);
    }
    function choose(): void {
        if (stick) {
            menuRequested(ControllerMaps.button(selected, family), "", ControllerMaps.sticks.map(s => ({ id: s, icon: s === current ? "check" : "game", label: ControllerMaps.stickNames[s] })), s => assign(s));
            return;
        }
        const names = ControllerMaps.usual.map(t => ControllerMaps.target(t, family));
        pickRequested(qsTr("What should %1 do?").arg(ControllerMaps.button(selected, family)), names, current ? ControllerMaps.target(current, family) : "",
            name => assign(ControllerMaps.usual[names.indexOf(name)]));
    }
    function choosePreset(): void {
        menuRequested(qsTr("Start from"), "", ["same", "mouse", "shooter", "arrows", "swap"].map(p => ({ id: p, icon: p === map.preset ? "check" : "game", label: ControllerMaps.presetNames[p], detail: ControllerMaps.presetDetails[p] })),
            p => ControllerMaps.set(subject, ControllerMaps.presets[p]));
    }

    Connections {
        target: Controllers
        enabled: box.shown
        function onPressed(place: string): void {
            if (box.subject && place !== "guide")
                box.select(place);
        }
    }
    // With nothing but the controller in the hands.
    Timer { running: box.shown && Controllers.hands.buttons.includes("east") && !Session.simulated; interval: 1200; onTriggered: { box.catching = false; box.close(); } }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.88 }
    MouseArea { anchors.fill: parent; enabled: box.shown; onClicked: box.close() }

    Panel {
        anchors.centerIn: parent
        scale: 0.96 + 0.04 * box.opacity
        width: Math.min(976, box.width - 24)
        height: 520
        MouseArea { anchors.fill: parent }
        Heading { id: head; x: 28; y: 18; width: 540; text: box.title; font.pixelSize: 22 }
        ControllerPicture {
            id: picture
            x: 28; y: 72
            family: box.family
            selected: box.selected
            changed: box.subject ? Object.keys(box.map.buttons).concat((box.map.left ?? "same") !== "same" ? ["stick-left"] : [], (box.map.right ?? "same") !== "same" ? ["stick-right"] : []) : []
            onPicked: place => { if (box.subject) box.select(place); }
        }
        DeckText {
            anchors { left: picture.left; right: picture.right; top: picture.bottom; topMargin: 14 }
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            lineHeight: 1.2
            color: Theme.quiet
            font.pixelSize: 14
            text: Controllers.devices.length === 0 ? qsTr("No controller is connected. The buttons can be tapped here.")
                : (box.subject ? qsTr("Press a button on the controller or tap it here.") : qsTr("Press everything once.")) + " " + qsTr("Holding %1 closes this.").arg(ControllerMaps.button("east", box.family))
        }

        Column {
            id: controls
            anchors { left: picture.right; leftMargin: 28; right: parent.right; rightMargin: 24; top: picture.top }
            spacing: 10
            visible: box.subject !== ""
            DeckButton {
                width: parent.width
                height: 50
                icon: "list"
                objectName: "presets"
                text: ControllerMaps.presetNames[box.map.preset] ?? ""
                onClicked: box.choosePreset()
            }
            DeckText {
                width: parent.width
                text: ControllerMaps.presetDetails[box.map.preset] ?? qsTr("What is changed has a coloured edge.")
                color: Theme.quiet
                font.pixelSize: 14
                wrapMode: Text.Wrap
                elide: Text.ElideNone
            }
            Item { width: 1; height: 6 }
            Heading { width: parent.width; text: box.selected ? ControllerMaps.button(box.selected, box.family) : qsTr("Nothing chosen"); font.pixelSize: 26 }
            DeckText {
                width: parent.width
                visible: box.selected !== ""
                text: box.catching ? qsTr("Now press a key or a combination on the keyboard")
                    : box.stick ? ControllerMaps.stickNames[box.current] ?? "" : box.current ? ControllerMaps.target(box.current, box.family) : qsTr("Stays as it is")
                color: box.catching ? Theme.accent : Theme.text
                font.pixelSize: 17
                font.weight: Font.DemiBold
                wrapMode: Text.Wrap
                elide: Text.ElideNone
            }
            Row {
                spacing: 8
                visible: box.selected !== ""
                DeckButton { objectName: "choose"; height: 48; primary: true; text: qsTr("Change"); onClicked: box.choose() }
                DeckButton {
                    objectName: "catch"
                    height: 48
                    visible: !box.stick
                    icon: "keyboard"
                    text: qsTr("Press a key")
                    onClicked: { box.catching = true; trap.forceActiveFocus(); }
                }
            }
            DeckButton {
                visible: box.stick
                height: 46
                text: ControllerMaps.button(box.side === "right" ? "r3" : "l3", box.family)
                onClicked: box.select(box.side === "right" ? "r3" : "l3")
            }
            DeckButton {
                visible: box.selected !== "" && !box.stick && box.current !== ""
                height: 46
                icon: "back"
                text: qsTr("As it was")
                onClicked: box.assign("")
            }
        }
        Column {
            anchors { left: picture.right; leftMargin: 28; right: parent.right; rightMargin: 24; top: picture.top }
            spacing: 12
            visible: box.subject === ""
            Repeater {
                model: Controllers.devices
                DeckText { required property var modelData; width: controls.width; text: modelData.name; font.weight: Font.DemiBold; wrapMode: Text.Wrap; elide: Text.ElideNone }
            }
            DeckText {
                width: parent.width
                color: Theme.quiet
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                lineHeight: 1.3
                text: Controllers.hands.buttons.map(b => ControllerMaps.button(b, box.family)).join("   ") || qsTr("Nothing is held")
            }
        }
        Item {
            id: trap
            Keys.onShortcutOverride: event => event.accepted = box.catching
            Keys.onPressed: event => {
                if (!box.catching)
                    return;
                event.accepted = true;
                const name = ControllerMaps.keyOf(event);
                if (name === "")
                    return;
                box.catching = false;
                box.assign(name);
                done.forceActiveFocus();
            }
        }
        DeckButton {
            id: done
            anchors { right: parent.right; bottom: parent.bottom; margins: 20 }
            height: 48
            text: qsTr("Done")
            onClicked: box.close()
        }
    }
}
