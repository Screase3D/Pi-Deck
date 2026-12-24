import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal menuRequested(string title, string text, var entries, var callback, var refused)
    readonly property var hints: [
        { key: "← ↑", label: qsTr("Move the button") },
        { key: "Tab", label: qsTr("Next button") },
        { key: "Enter", label: qsTr("Save") }
    ]
    readonly property string note: qsTr("Appears over games")
    readonly property Item entry: (stage.count > chosen ? stage.itemAt(chosen) : null) ?? save

    // An id of a console, a path of a game, or empty for everything else.
    property string target: Games.running.path ?? Games.consoles[0]?.id ?? "psp"
    readonly property var game: Games.list.find(g => g.path === target)
    readonly property string system: game ? game.console : target
    readonly property string targetName: game ? game.title : Games.consoles.find(c => c.id === target)?.name ?? (target === "" ? qsTr("Everything else") : target.toUpperCase())
    property var layout: PadLayouts.usual(system)
    property bool dirty: false
    property int chosen: 0
    readonly property var part: layout.parts[chosen] ?? null

    function load(): void {
        layout = game ? PadLayouts.of(game, Games.pads) : Games.pads[target] ?? PadLayouts.usual(target);
        chosen = 0;
        dirty = false;
    }
    onTargetChanged: load()
    Component.onCompleted: load()
    Connections { target: Games; function onPadsChanged(): void { if (!page.dirty) page.load(); } }

    function take(next: var): void {
        layout = next;
        dirty = true;
    }
    function change(at: int, values: var): void {
        take(Object.assign({}, layout, { parts: layout.parts.map((p, i) => i === at ? Object.assign({}, p, values) : p) }));
    }
    function place(at: int, x: real, y: real): void {
        const p = layout.parts[at], s = PadLayouts.extent(p.kind);
        const w = s.width * p.size / 2, h = s.height * p.size / 2, step = grid.on ? 8 : 1;
        change(at, { x: Math.max(w, Math.min(1024 - w, Math.round(x / step) * step)), y: Math.max(h, Math.min(600 - h, Math.round(y / step) * step)) });
    }
    function keep(): void {
        Games.setPad(target, layout);
        dirty = false;
    }
    function toggle(kind: string): void {
        const at = layout.parts.findIndex(p => p.kind === kind);
        if (at >= 0) {
            take(Object.assign({}, layout, { parts: layout.parts.filter((p, i) => i !== at) }));
            chosen = 0;
        } else {
            const spot = PadLayouts.spot(kind, layout.parts.map(p => p.kind).concat([kind]));
            take(Object.assign({}, layout, { parts: layout.parts.concat([{ kind: kind, x: spot[0], y: spot[1], size: 1, repeat: false }]) }));
            chosen = layout.parts.length - 1;
        }
    }

    Rectangle {
        id: screen
        anchors { left: parent.left; leftMargin: Theme.margin; top: parent.top; topMargin: 68 }
        width: 632
        height: 370
        radius: Theme.radius
        color: Theme.raised
        clip: true
        readonly property real k: width / 1024
        Image {
            anchors.fill: parent
            source: page.game?.cover || Scenes.source("sea-small.jpg")
            fillMode: Image.PreserveAspectCrop
            opacity: 0.75
        }
        Repeater {
            model: grid.on ? 24 : 0
            Rectangle {
                required property int index
                readonly property bool upright: index < 15
                x: upright ? (index + 1) * 64 * screen.k : 0
                y: upright ? 0 : (index - 14) * 60 * screen.k
                width: upright ? 1 : screen.width
                height: upright ? screen.height : 1
                color: Theme.night.text
                opacity: 0.14
            }
        }
        Repeater {
            id: stage
            model: page.layout.parts.length
            Item {
                id: item
                required property int index
                readonly property var part: page.layout.parts[index] ?? ({ kind: "start", x: 0, y: 0, size: 1 })
                readonly property size extent: PadLayouts.extent(part.kind)
                readonly property int radius: 10
                x: part.x * screen.k - width / 2
                y: part.y * screen.height / 600 - height / 2
                width: extent.width * part.size * screen.k
                height: extent.height * part.size * screen.k
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: PadLayouts.names[part.kind]
                onActiveFocusChanged: if (activeFocus) page.chosen = index
                Keys.onPressed: event => {
                    const step = event.modifiers & Qt.ShiftModifier ? 1 : 8;
                    const way = ({ [Qt.Key_Left]: [-step, 0], [Qt.Key_Right]: [step, 0], [Qt.Key_Up]: [0, -step], [Qt.Key_Down]: [0, step] })[event.key];
                    if (way)
                        page.place(index, part.x + way[0], part.y + way[1]);
                    else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
                        page.keep();
                    else if (event.key === Qt.Key_Delete)
                        page.toggle(part.kind);
                    else
                        return;
                    event.accepted = true;
                }
                PadPart { anchors.fill: parent; kind: item.part.kind; shapes: page.layout.shapes ?? false; opacity: page.layout.opacity }
                Rectangle {
                    anchors { fill: parent; margins: -4 }
                    visible: page.chosen === item.index
                    color: "transparent"
                    radius: 10
                    border { width: 2; color: Theme.accent }
                }
                MouseArea {
                    property point grip
                    anchors { fill: parent; margins: -4 }
                    preventStealing: true
                    onPressed: event => {
                        item.forceActiveFocus();
                        page.chosen = item.index;
                        grip = Qt.point(event.x - width / 2, event.y - height / 2);
                    }
                    onPositionChanged: event => {
                        const at = mapToItem(screen, event.x - grip.x, event.y - grip.y);
                        page.place(item.index, at.x / screen.k, at.y * 600 / screen.height);
                    }
                }
            }
        }
    }
    Row {
        anchors { left: screen.left; right: screen.right; top: screen.bottom; topMargin: 8 }
        spacing: 8
        DeckButton { height: 48; text: qsTr("Usual"); onClicked: page.take(PadLayouts.usual(page.system)) }
        DeckButton { height: 48; text: qsTr("Mirrored"); onClicked: page.take(PadLayouts.mirrored(page.layout)) }
        DeckButton { height: 48; text: qsTr("Larger"); onClicked: page.take(PadLayouts.sized(page.layout, 1.15)) }
        DeckButton { height: 48; text: qsTr("Smaller"); onClicked: page.take(PadLayouts.sized(page.layout, 0.87)) }
        DeckButton { id: grid; property bool on: true; height: 48; text: qsTr("Grid"); selected: on; onClicked: on = !on }
    }
    Panel {
        anchors { left: screen.right; leftMargin: Theme.gap; right: parent.right; rightMargin: Theme.margin; top: screen.top; bottom: parent.bottom; bottomMargin: 10 }
        Column {
            x: 16; y: 12
            width: parent.width - 32
            spacing: 8
            Heading { width: parent.width; text: page.part ? PadLayouts.names[page.part.kind] : qsTr("Nothing chosen"); font.pixelSize: 19 }
            SliderRow {
                width: parent.width
                enabled: !!page.part
                label: qsTr("Size")
                step: 0.05
                value: ((page.part?.size ?? 1) - 0.5) / 1.5
                text: Fmt.percent((page.part?.size ?? 1) * 100)
                onMoved: value => page.change(page.chosen, { size: Math.round((0.5 + value * 1.5) * 20) / 20 })
            }
            SliderRow {
                width: parent.width
                label: qsTr("Opacity")
                from: 0.2
                step: 0.05
                value: page.layout.opacity
                text: Fmt.percent(page.layout.opacity * 100)
                onMoved: value => page.take(Object.assign({}, page.layout, { opacity: value }))
            }
            SwitchRow {
                width: parent.width
                enabled: ["buttons", "pair", "l", "r"].includes(page.part?.kind ?? "")
                label: qsTr("Repeats while held")
                on: page.part?.repeat ?? false
                onToggled: page.change(page.chosen, { repeat: !on })
            }
            SwitchRow {
                width: parent.width
                label: qsTr("Shapes instead of letters")
                on: page.layout.shapes ?? false
                onToggled: page.take(Object.assign({}, page.layout, { shapes: !on }))
            }
            DeckButton {
                width: parent.width
                icon: "plus"
                text: qsTr("Buttons …")
                onClicked: page.menuRequested(qsTr("Which buttons?"), "", PadLayouts.all.map(k => ({ id: k, label: PadLayouts.names[k], icon: page.layout.parts.some(p => p.kind === k) ? "check" : "plus", marked: page.layout.parts.some(p => p.kind === k) })), k => page.toggle(k), null)
            }
        }
        DeckButton {
            id: save
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
            height: 54
            primary: true
            enabled: page.dirty
            text: page.dirty ? qsTr("Save") : qsTr("Saved")
            onClicked: page.keep()
        }
    }
    DeckButton {
        anchors { right: parent.right; rightMargin: Theme.margin; top: parent.top; topMargin: 10 }
        text: qsTr("For: %1").arg(page.targetName)
        onClicked: {
            const consoles = Games.consoles.map(c => ({ id: c.id, label: qsTr("All of %1").arg(c.name), icon: "game", marked: c.id === page.target }));
            const games = Games.list.map(g => ({ id: g.path, label: g.title, detail: g.consoleName, icon: "star", marked: g.path === page.target }));
            page.menuRequested(qsTr("For which games?"), "", consoles.concat([{ id: "", label: qsTr("Everything else"), icon: "grid", marked: page.target === "" }], games.length ? [{ heading: true, label: qsTr("Only one game") }] : [], games), id => page.target = id, null);
        }
    }
}
