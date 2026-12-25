import QtQuick
import PiDeck

// The picture behind the start page. Everything in it comes to rest after a
// moment, so that nothing is drawn while the deck is idle.
Item {
    id: backdrop

    // Value of `Prefs.background`.
    property string choice
    property int day: Math.floor((Date.now() - new Date().getTimezoneOffset() * 60000) / 86400000)
    // Which part of a tall picture is visible, 0 is the top.
    property real cut: 0.5
    // Without the veils that keep text readable.
    property bool bare: false
    readonly property var picture: Scenes.find(choice, day, Theme.bright)
    // Colours that can be read on the picture. Own pictures get a dark veil.
    readonly property var ink: picture.bright ? Theme.day : picture.id || picture.own ? Theme.night : Theme.now
    signal stirred

    function veil(strength: real): color { return Qt.rgba(ink.ground.r, ink.ground.g, ink.ground.b, strength); }

    function stir(): void {
        if (Theme.motion)
            stirred();
    }

    clip: true
    Rectangle { anchors.fill: parent; color: Theme.ground }

    // Drawn for 1024 wide, wider windows enlarge the whole picture.
    Item {
        visible: !!backdrop.picture.id
        width: 1024
        height: 410
        scale: parent.width / width
        transformOrigin: Item.TopLeft
        Image {
            width: 1024; height: 410
            source: backdrop.picture.id ? Scenes.source(backdrop.picture.id + ".jpg") : ""
            asynchronous: true
        }
        Repeater {
            model: backdrop.picture.parts ?? []
            Image {
                id: part
                required property var modelData
                x: modelData.x
                y: modelData.y
                width: modelData.width
                height: modelData.height
                source: Scenes.source(backdrop.picture.id + "-" + modelData.name + ".png")
                asynchronous: true
                smooth: true
                transformOrigin: Item.Bottom
                readonly property real calm: modelData.glow ? 0.5 : 1
                opacity: calm

                Connections {
                    target: backdrop
                    function onStirred(): void { if (!sway.running) sway.start(); }
                }
                // Swings out like a pendulum, every time a bit less.
                ParallelAnimation {
                    id: sway
                    component Swing: SequentialAnimation {
                        id: swing
                        property real rest
                        property real reach
                        property string along
                        property int beat: 950
                        NumberAnimation { target: part; property: swing.along; to: swing.rest + swing.reach; duration: swing.beat * 0.6; easing.type: Easing.OutSine }
                        NumberAnimation { target: part; property: swing.along; to: swing.rest - swing.reach * 0.7; duration: swing.beat; easing.type: Easing.InOutSine }
                        NumberAnimation { target: part; property: swing.along; to: swing.rest + swing.reach * 0.35; duration: swing.beat * 1.1; easing.type: Easing.InOutSine }
                        NumberAnimation { target: part; property: swing.along; to: swing.rest; duration: swing.beat * 1.2; easing.type: Easing.InOutSine }
                    }
                    Swing { along: "x"; rest: part.modelData.x; reach: part.modelData.dx; beat: 1200 }
                    Swing { along: "y"; rest: part.modelData.y; reach: part.modelData.dy; beat: 1050 }
                    Swing { along: "rotation"; rest: 0; reach: part.modelData.tilt }
                    Swing { along: "opacity"; rest: part.calm; reach: 1 - part.calm }
                }
            }
        }
    }
    Image {
        id: own
        visible: !!backdrop.picture.own
        width: parent.width
        height: Math.max(parent.height, implicitWidth > 0 ? width * implicitHeight / implicitWidth : 0)
        y: (parent.height - height) * backdrop.cut
        source: backdrop.picture.own ? Pictures.url(backdrop.picture.own) : ""
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        smooth: true
        opacity: status === Image.Ready ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.slow } }
    }
    // Slashes from the logo when there is no picture.
    Row {
        visible: !backdrop.picture.id && !backdrop.picture.own
        anchors { right: parent.right; rightMargin: 70; top: parent.top; topMargin: 84 }
        spacing: 40
        Repeater {
            model: 3
            Rectangle {
                required property int index
                width: 46; height: 230
                color: Theme.accent
                opacity: 0.16 + 0.1 * index
                transform: Matrix4x4 { matrix: Qt.matrix4x4(1, -0.38, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1) }
            }
        }
    }
    // Text on top has to stay readable, whatever the picture is.
    Rectangle {
        anchors.fill: parent
        visible: !backdrop.bare
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: backdrop.veil(0.9) }
            GradientStop { position: 0.55; color: backdrop.veil(backdrop.picture.own ? 0.25 : 0) }
        }
    }
    Rectangle {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        visible: !backdrop.bare
        // Text stands in here, so a change from dark to bright has to be short.
        height: backdrop.ink === Theme.now ? 130 : 44
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.rgba(Theme.ground.r, Theme.ground.g, Theme.ground.b, 0) }
            GradientStop { position: 1; color: Theme.ground }
        }
    }
}
