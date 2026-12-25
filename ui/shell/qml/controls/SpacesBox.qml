import QtQuick
import PiDeck

// All groups of windows at once. A window can be dragged from one to another.
Item {
    id: box

    property bool shown: false
    // The window the user came from, 0 without one.
    property int origin: 0
    signal closed
    signal homeRequested

    readonly property int most: 6
    // The one after the last is new, if that is not empty itself.
    readonly property bool room: Desk.spaces < most && Desk.windows.some(w => w.space === Desk.spaces)
    readonly property int cards: Desk.spaces + (room ? 1 : 0)

    function open(): void {
        shown = true;
        opacity = 1;
        Qt.callLater(focusStart);
    }
    // The window the user came from, or the space on the screen.
    function focusStart(): void {
        const card = grid.itemOf(Desk.space);
        (card?.tileOf(origin) ?? card)?.forceActiveFocus();
    }
    function finish(): void {
        shown = false;
        opacity = 0;
        origin = 0;
        ghost.window = null;
        closed();
    }
    function close(): void {
        if (!shown)
            return;
        const back = origin;
        finish();
        if (back)
            Desk.activate(back);
    }
    function go(space: int): void {
        const empty = !Desk.windows.some(w => w.space === space);
        finish();
        Desk.go(space);
        if (empty)
            homeRequested();
    }
    function show(window: int): void {
        finish();
        Desk.activate(window);
    }
    // In the order they were opened, so that nothing jumps.
    function windowsOf(space: int): var {
        return Desk.windows.filter(w => w.space === space).sort((a, b) => a.part && b.part ? a.part[0] - b.part[0] : a.id - b.id);
    }
    function move(window: var, space: int): void {
        if (window.space !== space && space <= cards)
            Desk.moveTo(window.id, space);
    }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { anchors.fill: parent; color: Theme.ground }
    MouseArea { anchors.fill: parent; enabled: box.shown; onClicked: box.close() }

    Heading { id: head; x: Theme.margin; y: 18; text: qsTr("Workspaces"); font.pixelSize: 22 }
    DeckText {
        anchors { left: head.right; leftMargin: 18; right: done.left; rightMargin: 12; baseline: head.baseline }
        text: qsTr("Drag a window to where it belongs")
        color: Theme.quiet
        font.pixelSize: 15
    }
    DeckButton {
        id: done
        anchors { right: parent.right; rightMargin: Theme.margin; top: parent.top; topMargin: 12 }
        implicitHeight: 44
        text: qsTr("Close")
        onClicked: box.close()
    }

    Grid {
        id: grid
        readonly property real room: box.height - 72 - 52
        readonly property int lines: Math.ceil(box.cards / columns)
        // As large as both directions allow.
        readonly property real wide: Math.min((box.width - 2 * Theme.margin - (columns - 1) * spacing) / columns, ((room - (lines - 1) * spacing) / lines - 34) * 1.7)
        function itemOf(space: int): Item { return spaces.itemAt(space - 1); }
        // Which space is at this place, 0 for none.
        function at(x: real, y: real): int {
            for (let i = 0; i < spaces.count; ++i) {
                const card = spaces.itemAt(i), p = card.mapFromItem(box, x, y);
                if (p.x >= 0 && p.y >= 0 && p.x < card.width && p.y < card.height)
                    return i + 1;
            }
            return 0;
        }
        anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 72 + (room - height) / 2 }
        columns: box.cards <= 2 ? 2 : box.cards === 4 ? 2 : 3
        spacing: 16
        Repeater {
            id: spaces
            model: box.shown || box.opacity > 0 ? box.cards : 0
            Rectangle {
                id: card
                required property int index
                readonly property int number: index + 1
                readonly property bool fresh: number > Desk.spaces
                readonly property bool here: number === Desk.space
                readonly property var windows: box.windowsOf(number)
                readonly property bool target: ghost.window !== null && ghost.over === number && ghost.window.space !== number
                function tileOf(window: int): Item {
                    const i = windows.findIndex(w => w.id === window);
                    return i >= 0 ? tiles.itemAt(i) : null;
                }
                width: grid.wide
                height: Math.round(width / 1.7) + 34
                radius: Theme.radius
                color: target ? Theme.raised : Theme.surface
                border.color: target || here ? Theme.accent : Theme.line
                border.width: target || here ? 2 : 1
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: fresh ? qsTr("New workspace") : qsTr("Workspace %1").arg(number)
                Accessible.onPressAction: box.go(number)
                Keys.onReturnPressed: box.go(number)
                Keys.onEnterPressed: box.go(number)
                Keys.onSpacePressed: box.go(number)
                Behavior on color { ColorAnimation { duration: Theme.quick } }
                // Not also the ground below, which leads back.
                MouseArea { anchors.fill: parent; onClicked: box.go(card.number) }

                Item {
                    id: view
                    anchors { left: parent.left; right: parent.right; top: parent.top; bottom: foot.top; margins: 7; bottomMargin: 0 }
                    // Two that share the screen lie next to each other here too.
                    readonly property int columns: card.windows.length <= 1 ? 1 : card.windows.length <= 4 ? 2 : 3
                    readonly property int lines: Math.max(1, Math.ceil(card.windows.length / columns))
                    readonly property real gap: 6
                    Repeater {
                        id: tiles
                        model: card.windows.length
                        Rectangle {
                            id: tile
                            required property int index
                            readonly property var window: card.windows[index] ?? ({ id: 0, app: "", program: "", title: "", space: card.number })
                            readonly property var program: {
                                Programs.list;
                                return Programs.of(window.program ?? "", window.app ?? "");
                            }
                            readonly property string name: program.name ?? window.app ?? ""
                            x: (index % view.columns) * (width + view.gap)
                            y: Math.floor(index / view.columns) * (height + view.gap)
                            width: (view.width - (view.columns - 1) * view.gap) / view.columns
                            height: (view.height - (view.lines - 1) * view.gap) / view.lines
                            radius: 6
                            color: Theme.tone(name)
                            opacity: ghost.window?.id === window.id ? 0.35 : 1
                            activeFocusOnTab: true
                            Accessible.role: Accessible.Button
                            Accessible.name: name
                            Accessible.description: window.title ?? ""
                            Accessible.onPressAction: box.show(window.id)
                            Keys.onPressed: event => {
                                if (event.isAutoRepeat)
                                    return;
                                if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key)) {
                                    box.show(window.id);
                                } else if (event.key === Qt.Key_Delete) {
                                    box.shut(window.id);
                                } else if (event.key >= Qt.Key_1 && event.key < Qt.Key_1 + box.most) {
                                    const id = window.id, space = event.key - Qt.Key_0;
                                    box.follow = id;
                                    box.move(window, space);
                                } else {
                                    return;
                                }
                                event.accepted = true;
                            }
                            ProgramIcon {
                                anchors.centerIn: parent
                                visible: !picture.ready
                                width: Math.min(56, parent.height * 0.5); height: width
                                program: tile.program
                                name: tile.name
                            }
                            RoundPicture {
                                id: picture
                                anchors.fill: parent
                                ground: card.color
                                source: Desk.pictures[tile.window.id] ?? ""
                                verticalAlignment: Image.AlignTop
                            }
                            Rectangle {
                                anchors { left: parent.left; bottom: parent.bottom; margins: 6 }
                                width: Math.min(label.implicitWidth + 16, parent.width - 12); height: 24
                                radius: 12
                                color: Qt.rgba(0, 0, 0, 0.72)
                                DeckText {
                                    id: label
                                    anchors { left: parent.left; leftMargin: 8; right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                                    text: tile.name
                                    color: "white"
                                    font.pixelSize: 13
                                }
                            }
                            MouseArea {
                                id: hand
                                property point begun
                                property bool dragged: false
                                anchors.fill: parent
                                preventStealing: true
                                onPressed: mouse => {
                                    begun = Qt.point(mouse.x, mouse.y);
                                    dragged = false;
                                }
                                onPositionChanged: mouse => {
                                    if (!dragged && Math.hypot(mouse.x - begun.x, mouse.y - begun.y) < 14)
                                        return;
                                    dragged = true;
                                    const p = mapToItem(box, mouse.x, mouse.y);
                                    ghost.follow(tile.window, tile.name, p.x, p.y);
                                }
                                onReleased: {
                                    if (!dragged) {
                                        tile.forceActiveFocus();
                                        box.show(tile.window.id);
                                        return;
                                    }
                                    const window = ghost.window, space = ghost.over;
                                    ghost.window = null;
                                    if (window && space > 0)
                                        box.move(window, space);
                                }
                                onCanceled: ghost.window = null
                            }
                            DeckButton {
                                anchors { right: parent.right; top: parent.top; margins: 2 }
                                width: 40; height: 40
                                padding: 0
                                visible: tile.width > 90
                                icon: "close"
                                color: Qt.rgba(0, 0, 0, 0.55)
                                border.width: 0
                                radius: 20
                                scale: 0.8
                                activeFocusOnTab: false
                                Accessible.name: qsTr("Close %1").arg(tile.name)
                                onClicked: box.shut(tile.window.id)
                                MouseArea { anchors.fill: parent; z: -1 }
                            }
                        }
                    }
                    Glyph {
                        anchors.centerIn: parent
                        visible: card.windows.length === 0
                        name: card.fresh ? "plus" : "home"
                        tone: Theme.quiet
                        size: 34
                    }
                }
                Item {
                    id: foot
                    anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                    height: 34
                    DeckText {
                        anchors { left: parent.left; leftMargin: 14; right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
                        text: card.fresh ? qsTr("New workspace") : card.number + (card.windows.length === 0 ? "  ·  " + qsTr("empty") : "")
                        color: card.here ? Theme.accent : Theme.quiet
                        font.family: card.fresh ? Theme.body : Theme.display
                        font.weight: Font.Bold
                        font.pixelSize: 15
                    }
                }
            }
        }
    }
    function shut(window: int): void {
        if (origin === window)
            origin = 0;
        Desk.close(window);
    }
    // The focus goes along when a key has moved the window.
    property int follow: 0
    Connections {
        target: Desk
        enabled: box.shown
        function onWindowsChanged(): void {
            const id = box.follow;
            if (id === 0)
                return;
            box.follow = 0;
            Qt.callLater(() => grid.itemOf(Desk.windows.find(w => w.id === id)?.space ?? 0)?.tileOf(id)?.forceActiveFocus());
        }
    }

    Row {
        anchors { left: parent.left; leftMargin: Theme.margin; bottom: parent.bottom; bottomMargin: 12 }
        spacing: 22
        KeyHint { key: "Enter"; label: qsTr("Go there") }
        KeyHint { key: "1 … 6"; label: qsTr("Move the window") }
        KeyHint { key: qsTr("Del"); label: qsTr("Close") }
        KeyHint { key: "Esc"; label: qsTr("Back") }
    }

    // What the finger holds.
    Rectangle {
        id: ghost
        property var window: null
        property string name
        property int over: 0
        function follow(what: var, title: string, x: real, y: real): void {
            window = what;
            name = title;
            ghost.x = x - width / 2;
            ghost.y = y - height / 2;
            over = grid.at(x, y);
        }
        visible: window !== null
        width: 180; height: 106
        radius: Theme.buttonRadius
        color: Theme.tone(name)
        border.color: Theme.accent
        border.width: 2
        opacity: 0.92
        rotation: -2
        RoundPicture {
            anchors { fill: parent; margins: 2 }
            ground: Theme.ground
            source: ghost.window ? Desk.pictures[ghost.window.id] ?? "" : ""
            verticalAlignment: Image.AlignTop
        }
        DeckText {
            anchors.centerIn: parent
            visible: ghost.window !== null && !Desk.pictures[ghost.window.id]
            text: ghost.name
            color: "white"
        }
    }
}
