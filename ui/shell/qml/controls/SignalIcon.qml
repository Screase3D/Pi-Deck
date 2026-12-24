import QtQuick
import PiDeck

// Wi-Fi with its strength, a plug for a cable, crossed out without either.
Canvas {
    id: icon

    readonly property string kind: Network.kind
    // Drawn again only when an arc appears or goes.
    readonly property int arcs: Network.strength > 66 ? 3 : Network.strength > 33 ? 2 : 1
    // A palette, see Theme.
    property var ink: Theme.now
    property color tone: ink.text
    onToneChanged: requestPaint()

    width: 20
    height: 20
    visible: kind.length > 0
    Accessible.role: Accessible.Graphic
    Accessible.name: kind === "wifi" ? qsTr("Wi-Fi, %1 %").arg(Network.strength) : kind === "ethernet" ? qsTr("Network cable") : qsTr("No network")
    onKindChanged: requestPaint()
    onArcsChanged: requestPaint()
    onPaint: {
        const ctx = getContext("2d");
        ctx.reset();
        ctx.scale(width / 24, height / 24);
        ctx.lineWidth = 2.2;
        ctx.lineCap = "round";
        ctx.strokeStyle = ctx.fillStyle = tone;
        if (kind === "ethernet") {
            ctx.strokeRect(4, 5, 16, 12);
            ctx.beginPath();
            ctx.moveTo(12, 17);
            ctx.lineTo(12, 21);
            ctx.moveTo(8, 21);
            ctx.lineTo(16, 21);
            ctx.stroke();
            return;
        }
        ctx.beginPath();
        ctx.arc(12, 19.5, 1.6, 0, 2 * Math.PI);
        ctx.fill();
        [6, 10.5, 15].forEach((radius, i) => {
            ctx.globalAlpha = kind === "wifi" && i < arcs ? 1 : 0.28;
            ctx.beginPath();
            ctx.arc(12, 19.5, radius, 1.25 * Math.PI, 1.75 * Math.PI);
            ctx.stroke();
        });
        if (kind === "none") {
            ctx.globalAlpha = 1;
            ctx.beginPath();
            ctx.moveTo(4, 3);
            ctx.lineTo(20, 21);
            ctx.stroke();
        }
    }
}
