pragma Singleton
import QtQuick

// What the buttons of real controllers do in other programs. The helper of the
// session does the work, see crates/pideck-session/src/gamepad.rs.
QtObject {
    // `Prefs` and `Programs`, from the window. Two singletons that both import
    // the module would wait for each other.
    property var prefs: null
    property var programs: null

    readonly property var places: ["south", "east", "west", "north", "up", "down", "left", "right", "l1", "r1", "l2", "r2", "l3", "r3", "select", "start"]
    readonly property var presets: ({
        same: { preset: "same", left: "same", right: "same", buttons: {} },
        swap: { preset: "swap", left: "same", right: "same", buttons: { south: "pad-east", east: "pad-south", west: "pad-north", north: "pad-west" } },
        mouse: { preset: "mouse", left: "pointer", right: "wheel", buttons: {
            south: "mouse-left", east: "escape", west: "mouse-right", north: "enter", up: "up", down: "down", left: "left", right: "right",
            l1: "alt+left", r1: "ctrl+tab", l2: "page-up", r2: "page-down", l3: "mouse-middle", r3: "none", select: "super+k", start: "f11" } },
        shooter: { preset: "shooter", left: "wasd", right: "pointer", buttons: {
            south: "space", east: "ctrl", west: "r", north: "e", up: "1", right: "2", down: "3", left: "4",
            l1: "q", r1: "f", l2: "mouse-right", r2: "mouse-left", l3: "shift", r3: "c", select: "tab", start: "escape" } },
        arrows: { preset: "arrows", left: "arrows", right: "nothing", buttons: {
            south: "enter", east: "escape", west: "space", north: "ctrl", up: "up", down: "down", left: "left", right: "right",
            l1: "page-up", r1: "page-down", l2: "alt", r2: "shift", l3: "none", r3: "none", select: "tab", start: "enter" } }
    })
    readonly property var presetNames: ({
        same: qsTr("Unchanged"), swap: qsTr("A and B swapped"), mouse: qsTr("Mouse"), shooter: qsTr("W A S D and mouse"), arrows: qsTr("Arrow keys"), own: qsTr("Your own")
    })
    readonly property var presetDetails: ({
        same: qsTr("Programs see the controller as it is"), swap: qsTr("X and Y as well"), mouse: qsTr("Left stick moves the pointer, right stick scrolls, A clicks"),
        shooter: qsTr("For games that know no controller"), arrows: qsTr("For older games")
    })
    readonly property var sticks: ["same", "other", "pointer", "wheel", "arrows", "wasd", "nothing"]
    readonly property var stickNames: ({
        same: qsTr("Stays a stick"), other: qsTr("Like the other stick"), pointer: qsTr("Mouse pointer"), wheel: qsTr("Mouse wheel"),
        arrows: qsTr("Arrow keys"), wasd: "W A S D", nothing: qsTr("Nothing")
    })

    // ------------------------------------------------- what is saved
    // `games`, or the id of a program.
    readonly property var all: {
        try {
            return JSON.parse(prefs?.controllerMaps || "{}");
        } catch (e) {
            return ({});
        }
    }
    function of(key: string): var {
        return all[key] ?? presets.same;
    }
    function set(key: string, map: var): void {
        const next = Object.assign({}, all);
        if (map)
            next[key] = map;
        else
            delete next[key];
        prefs.controllerMaps = JSON.stringify(next);
    }

    // Those that play games but are not in the category for them, or bring a
    // way of their own to use controllers.
    readonly property var players: /moonlight|steam|heroic|lutris|retroarch|ppsspp|dolphin-emu|pcsx|duckstation|melonds|mgba|scummvm|dosbox|rpcs|emulationstation|es-de|gamescope|waydroid|bottles/i
    function isGame(program: string): bool {
        return players.test(program) || (programs.list.find(p => p.id === program)?.game ?? false);
    }
    // For the window in front. Empty means that nobody interferes.
    function wanted(program: string, playing: bool): var {
        if (!program || !prefs)
            return ({});
        const known = programs.list.some(p => p.id === program);
        const map = all[program] ?? (playing || isGame(program) || !known ? all.games : prefs.controllerMouse ? presets.mouse : undefined);
        if (map === undefined || map.preset === "same")
            return ({});
        return { left: map.left, right: map.right, buttons: map.buttons, speed: prefs.controllerSpeed, layout: prefs.keyLayout };
    }

    // ------------------------------------------------------ their names
    readonly property var letters: ({
        xbox: { south: "A", east: "B", west: "X", north: "Y", l1: "LB", r1: "RB", l2: "LT", r2: "RT", select: qsTr("View"), start: qsTr("Menu") },
        playstation: { south: "✕", east: "○", west: "□", north: "△", l1: "L1", r1: "R1", l2: "L2", r2: "R2", select: "Create", start: "Options" },
        nintendo: { south: "B", east: "A", west: "Y", north: "X", l1: "L", r1: "R", l2: "ZL", r2: "ZR", select: "−", start: "+" }
    })
    function button(place: string, family: string): string {
        const letter = (letters[family] ?? letters.xbox)[place];
        if (letter !== undefined)
            return letter;
        switch (place) {
        case "up": return "↑";
        case "down": return "↓";
        case "left": return "←";
        case "right": return "→";
        case "l3": return qsTr("Left stick, pressed");
        case "r3": return qsTr("Right stick, pressed");
        case "guide": return qsTr("Button in the middle");
        case "stick-left": return qsTr("Left stick");
        case "stick-right": return qsTr("Right stick");
        }
        return place;
    }
    readonly property var keyNames: ({
        enter: "Enter", escape: "Esc", space: qsTr("Space"), tab: "Tab", backspace: qsTr("Backspace"), "delete": qsTr("Delete"), insert: qsTr("Insert"),
        home: qsTr("Home key"), end: qsTr("End key"), "page-up": qsTr("Page up"), "page-down": qsTr("Page down"), up: "↑", down: "↓", left: "←", right: "→",
        shift: "Shift", ctrl: qsTr("Ctrl"), alt: "Alt", "super": "Super", "volume-up": qsTr("Louder"), "volume-down": qsTr("Quieter"),
        play: qsTr("Play and pause"), next: qsTr("Next title"),
        "mouse-left": qsTr("Left mouse button"), "mouse-right": qsTr("Right mouse button"), "mouse-middle": qsTr("Middle mouse button"),
        "wheel-up": qsTr("Wheel up"), "wheel-down": qsTr("Wheel down"), none: qsTr("Nothing")
    })
    // Combinations somebody may not know by heart.
    readonly property var known: ({
        "super+k": qsTr("Keyboard on the screen"), "alt+left": qsTr("Back (Alt + ←)"), "alt+f4": qsTr("Close the program"), "ctrl+tab": qsTr("Next tab"),
        "super+p": qsTr("Picture of the screen"), "alt+tab": qsTr("Next program")
    })
    function target(text: string, family: string): string {
        if (known[text] !== undefined)
            return known[text];
        if (text.startsWith("pad-"))
            return qsTr("Button %1").arg(button(text.slice(4), family));
        return text.split("+").map(k => keyNames[k] ?? k.toUpperCase()).join(" + ");
    }
    readonly property var usual: ["none", "mouse-left", "mouse-right", "mouse-middle", "wheel-up", "wheel-down", "enter", "escape", "space", "tab", "up", "down", "left", "right",
        "page-up", "page-down", "backspace", "shift", "ctrl", "alt", "super+k", "alt+left", "ctrl+tab", "alt+tab", "alt+f4", "super+p", "volume-up", "volume-down", "play", "next",
        "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12"].concat(places.map(p => "pad-" + p))

    // The name for a key of the keyboard, empty for those nobody can use.
    function keyOf(event: var): string {
        const named = {};
        [["enter", Qt.Key_Return], ["enter", Qt.Key_Enter], ["space", Qt.Key_Space], ["tab", Qt.Key_Tab], ["tab", Qt.Key_Backtab], ["backspace", Qt.Key_Backspace],
            ["delete", Qt.Key_Delete], ["insert", Qt.Key_Insert], ["home", Qt.Key_Home], ["end", Qt.Key_End], ["page-up", Qt.Key_PageUp], ["page-down", Qt.Key_PageDown],
            ["up", Qt.Key_Up], ["down", Qt.Key_Down], ["left", Qt.Key_Left], ["right", Qt.Key_Right], ["escape", Qt.Key_Escape]].forEach(([name, code]) => named[code] = name);
        const code = event.key;
        let name = named[code] ?? "";
        if (code >= Qt.Key_F1 && code <= Qt.Key_F12)
            name = "f" + (code - Qt.Key_F1 + 1);
        else if ((code >= Qt.Key_A && code <= Qt.Key_Z) || (code >= Qt.Key_0 && code <= Qt.Key_9))
            name = String.fromCharCode(code).toLowerCase();
        if (name === "")
            return "";
        const held = [[Qt.ControlModifier, "ctrl"], [Qt.AltModifier, "alt"], [Qt.ShiftModifier, "shift"], [Qt.MetaModifier, "super"]];
        return held.filter(([flag]) => event.modifiers & flag).map(([, word]) => word).concat([name]).slice(-4).join("+");
    }
}
