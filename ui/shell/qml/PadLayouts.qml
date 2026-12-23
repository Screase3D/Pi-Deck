pragma Singleton
import QtQuick

// Which touch buttons a console needs and where they usually are, on a screen
// of 1024 × 600.
QtObject {
    readonly property var kinds: ({
        psp: ["stick", "cross", "buttons", "l", "r", "select", "start"],
        psx: ["stick", "cross", "buttons", "l", "r", "l2", "r2", "select", "start"],
        gba: ["cross", "pair", "l", "r", "select", "start"],
        gb: ["cross", "pair", "select", "start"], nes: ["cross", "pair", "select", "start"], pce: ["cross", "pair", "select", "start"],
        sms: ["cross", "pair", "start"], gg: ["cross", "pair", "start"],
        snes: ["cross", "buttons", "l", "r", "select", "start"], nds: ["cross", "buttons", "l", "r", "select", "start"],
        md: ["cross", "buttons", "l", "r", "start"], arcade: ["cross", "buttons", "l", "r", "select", "start"],
        n64: ["stick", "cross", "buttons", "right-stick", "l", "r", "l2", "start"],
        gc: ["stick", "cross", "buttons", "right-stick", "l2", "r2", "r", "start"], dc: ["stick", "cross", "buttons", "l2", "r2", "start"]
    })
    readonly property var all: ["cross", "stick", "right-stick", "buttons", "pair", "l", "r", "l2", "r2", "select", "start"]
    readonly property var names: ({
        cross: qsTr("Cross"), stick: qsTr("Stick"), "right-stick": qsTr("Right stick"), buttons: qsTr("Four buttons"), pair: qsTr("Two buttons"),
        l: "L", r: "R", l2: "L2", r2: "R2", select: "Select", start: "Start"
    })
    // Width and height at the usual size, the same as in pad.rs.
    function extent(kind: string): size {
        switch (kind) {
        case "cross": return Qt.size(176, 176);
        case "stick":
        case "right-stick": return Qt.size(164, 164);
        case "buttons": return Qt.size(196, 196);
        case "pair": return Qt.size(190, 150);
        case "select":
        case "start": return Qt.size(98, 46);
        }
        return Qt.size(118, 58);
    }
    function spot(kind: string, wanted: var): var {
        const both = wanted.includes("stick") && wanted.includes("cross");
        switch (kind) {
        case "stick": return [122, 470];
        case "cross": return both ? [122, 262] : [128, 400];
        case "buttons": return wanted.includes("right-stick") ? [900, 262] : [894, 386];
        case "right-stick": return [902, 478];
        case "pair": return [896, 404];
        case "l": return [76, 58];
        case "r": return [948, 58];
        case "l2": return [212, 58];
        case "r2": return [812, 58];
        case "select": return [446, 566];
        }
        return [578, 566];
    }
    function usual(console: string): var {
        const wanted = kinds[console] ?? all.filter(k => k !== "pair");
        return {
            opacity: 0.7, shapes: console === "psp" || console === "psx",
            parts: wanted.map(k => { const at = spot(k, wanted); return { kind: k, x: at[0], y: at[1], size: 1, repeat: false }; })
        };
    }
    function mirrored(layout: var): var {
        return Object.assign({}, layout, { parts: layout.parts.map(p => Object.assign({}, p, { x: 1024 - p.x })) });
    }
    function sized(layout: var, by: real): var {
        return Object.assign({}, layout, { parts: layout.parts.map(p => {
            const s = extent(p.kind), size = Math.min(1.6, p.size * by);
            // Stays on the screen.
            const x = Math.max(s.width * size / 2, Math.min(1024 - s.width * size / 2, p.x)), y = Math.max(s.height * size / 2, Math.min(600 - s.height * size / 2, p.y));
            return Object.assign({}, p, { size: size, x: x, y: y });
        }) });
    }
    // The closest one of the layouts somebody has made.
    function of(game: var, pads: var): var {
        return pads[game.path] ?? pads[game.console] ?? pads[""] ?? usual(game.console ?? "");
    }
}
