import QtQuick
import PiDeck

// A controller of no particular maker that shows what is held.
Item {
    id: picture

    property string family: "xbox"
    property string selected
    // Places with something else on them.
    property var changed: []
    readonly property var hands: Controllers.hands
    signal picked(string place)

    implicitWidth: 520
    implicitHeight: 316
    function held(place: string): bool { return hands.buttons.includes(place); }

    component Part: Rectangle {
        id: part
        property string place
        property string label: ControllerMaps.button(place, picture.family)
        property real fontSize: 15
        readonly property bool down: picture.held(place)
        readonly property bool chosen: picture.selected === place
        radius: height / 2
        color: down ? Theme.accent : Theme.raised
        border.width: chosen ? 3 : picture.changed.includes(place) ? 2 : 1
        border.color: chosen || picture.changed.includes(place) ? Theme.accent : Theme.line
        Accessible.role: Accessible.Button
        Accessible.name: ControllerMaps.button(place, picture.family)
        DeckText { anchors.centerIn: parent; text: part.label; color: part.down ? Theme.accentText : Theme.text; font.weight: Font.Bold; font.pixelSize: part.fontSize }
        Tap { margin: 4; onHit: picture.picked(part.place) }
    }
    component Trigger: Rectangle {
        id: trigger
        property string place
        property int at: 0
        readonly property bool chosen: picture.selected === place
        width: 116; height: 34
        radius: 12
        clip: true
        color: Theme.raised
        border.width: chosen ? 3 : picture.changed.includes(place) ? 2 : 1
        border.color: chosen || picture.changed.includes(place) ? Theme.accent : Theme.line
        Accessible.role: Accessible.Button
        Accessible.name: label.text
        Rectangle { x: 3; y: 3; height: parent.height - 6; width: (parent.width - 6) * Math.max(picture.hands.pull[trigger.at], picture.held(trigger.place) ? 0.4 : 0); radius: 9; color: Theme.accent }
        DeckText { id: label; anchors.centerIn: parent; text: ControllerMaps.button(trigger.place, picture.family); font.weight: Font.Bold; font.pixelSize: 15 }
        Tap { margin: 4; onHit: picture.picked(trigger.place) }
    }
    component Stick: Rectangle {
        id: stick
        property string place
        property string pressed
        property var at: ({ x: 0, y: 0 })
        readonly property bool chosen: picture.selected === place || picture.selected === pressed
        width: 96; height: 96
        radius: 48
        color: Theme.ground
        border.width: chosen ? 3 : picture.changed.includes(place) || picture.changed.includes(pressed) ? 2 : 1
        border.color: chosen || picture.changed.includes(place) || picture.changed.includes(pressed) ? Theme.accent : Theme.line
        Accessible.role: Accessible.Button
        Accessible.name: ControllerMaps.button(place, picture.family)
        Rectangle {
            width: 56; height: 56
            radius: 28
            x: 20 + 18 * stick.at.x
            y: 20 + 18 * stick.at.y
            color: picture.held(stick.pressed) || Math.hypot(stick.at.x, stick.at.y) > 0.14 ? Theme.accent : Theme.raised
            border.color: Theme.line
        }
        Tap { onHit: picture.picked(stick.place) }
    }

    Trigger { x: 52; y: 0; place: "l2"; at: 0 }
    Trigger { x: 352; y: 0; place: "r2"; at: 1 }
    Part { x: 52; y: 40; width: 116; height: 30; radius: 10; place: "l1" }
    Part { x: 352; y: 40; width: 116; height: 30; radius: 10; place: "r1" }
    Rectangle { x: 0; y: 78; width: 520; height: 234; radius: 104; color: Theme.surface; border.color: Theme.line }

    Stick { x: 62; y: 100; place: "stick-left"; pressed: "l3"; at: picture.hands.left }
    Stick { x: 290; y: 202; place: "stick-right"; pressed: "r3"; at: picture.hands.right }

    Repeater {
        model: [["up", 1, 0], ["left", 0, 1], ["right", 2, 1], ["down", 1, 2]]
        Part {
            required property var modelData
            x: 138 + modelData[1] * 33
            y: 202 + modelData[2] * 33
            width: 32; height: 32
            radius: 7
            place: modelData[0]
        }
    }
    Repeater {
        model: [["north", 1, 0], ["west", 0, 1], ["east", 2, 1], ["south", 1, 2]]
        Part {
            required property var modelData
            x: 352 + modelData[1] * 36
            y: 92 + modelData[2] * 36
            width: 42; height: 42
            fontSize: 17
            place: modelData[0]
        }
    }
    Part { x: 178; y: 134; width: 58; height: 26; place: "select"; fontSize: 12 }
    Part { x: 284; y: 134; width: 58; height: 26; place: "start"; fontSize: 12 }
    Rectangle {
        x: 243; y: 92
        width: 34; height: 34
        radius: 17
        color: picture.held("guide") ? Theme.accent : Theme.ground
        border.color: Theme.line
        Glyph { anchors.centerIn: parent; name: "home"; size: 18; tone: picture.held("guide") ? Theme.accentText : Theme.quiet }
    }
}
