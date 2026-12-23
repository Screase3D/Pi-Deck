import QtQuick
import PiDeck

Rectangle {
    id: icon

    property real speed: 0

    width: 78
    height: 78
    radius: width / 2
    color: Theme.raised
    border.color: Theme.line
    border.width: 2
    Accessible.ignored: true

    Canvas {
        id: blades
        property color color: Theme.accent
        anchors.fill: parent
        onColorChanged: requestPaint()
        onPaint: {
            const ctx = getContext("2d");
            ctx.reset();
            ctx.translate(width / 2, height / 2);
            ctx.fillStyle = color;
            for (let i = 0; i < 5; ++i) {
                ctx.rotate(2 * Math.PI / 5);
                ctx.beginPath();
                ctx.moveTo(0, -6);
                ctx.bezierCurveTo(-12, -14, -12, -34, 4, -34);
                ctx.bezierCurveTo(16, -34, 14, -16, 3, -5);
                ctx.closePath();
                ctx.fill();
            }
        }
        // Quicker with more air, but always slow enough for the eye.
        RotationAnimator on rotation {
            from: 0
            to: 360
            loops: Animation.Infinite
            duration: Math.round(4200 - 34 * Math.min(100, icon.speed))
            running: icon.speed > 0 && icon.visible && !Session.simulated
        }
    }
    Rectangle {
        anchors.centerIn: parent
        width: 18; height: 18; radius: 9
        color: Theme.surface
    }
}
