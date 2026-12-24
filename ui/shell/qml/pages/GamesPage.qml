import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal offerRequested(string title, string text, string action, var callback)
    signal confirmRequested(string title, string text, string action, var callback)
    // The names of the sister pages end here, set by the host.
    property real taken: 400
    signal openRequested(string id)
    signal menuRequested(string title, string text, var entries, var callback, var refused)
    readonly property var hints: Games.list.length === 0 ? [{ key: "Esc", label: qsTr("Back") }] : [
        { key: "Enter", label: qsTr("Play") },
        { key: "F", label: qsTr("Favourite") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: Transfers.current.kind ? Fmt.transfer(Transfers.current) : Games.looking ? qsTr("Looking for games …") : ""
    readonly property Item entry: grid.contentHeight > 0 ? grid.itemAtIndex(Math.max(0, grid.at)) : null
    onShownChanged: {
        if (shown) {
            sortAgain();
            Games.refresh();
        }
    }

    // What was played last comes first, but nothing moves while somebody looks.
    property var ranks: ({})
    function sortAgain(): void {
        const next = {};
        [...Games.list].sort((a, b) => (b.last ?? 0) - (a.last ?? 0)).forEach((g, i) => next[g.path] = i);
        ranks = next;
    }
    Connections {
        target: Games
        function onListChanged(): void {
            if (!page.shown || Games.list.some(g => page.ranks[g.path] === undefined))
                page.sortAgain();
        }
    }

    // An id of a console, `favourites`, or empty for all.
    property string filter: ""
    readonly property var games: {
        const all = Games.list;
        const some = filter === "" ? all : filter === "favourites" ? all.filter(g => g.favourite) : all.filter(g => g.console === filter);
        return [...some].sort((a, b) => (ranks[a.path] ?? 0) - (ranks[b.path] ?? 0));
    }
    property string chosen
    readonly property var game: games.find(g => g.path === chosen) ?? games[0] ?? ({})

    ListView {
        id: filters
        anchors { left: parent.left; leftMargin: page.taken + 16; right: parent.right; top: parent.top; topMargin: 6 }
        height: 60
        orientation: ListView.Horizontal
        clip: true
        leftMargin: 6
        rightMargin: Theme.margin
        spacing: 8
        keyNavigationEnabled: false
        interactive: contentWidth > width
        boundsBehavior: Flickable.StopAtBounds
        visible: Games.list.length > 0
        model: [{ id: "", name: qsTr("All") }].concat(Games.list.some(g => g.favourite) ? [{ id: "favourites", name: qsTr("Favourites") }] : [], Games.consoles)
        delegate: DeckButton {
            required property var modelData
            y: 6
            text: modelData.name
            selected: page.filter === modelData.id
            onClicked: page.filter = modelData.id
        }
    }
    GridView {
        id: grid
        property int at: 0
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: 8; top: filters.bottom; bottom: parent.bottom }
        cellWidth: Math.floor(width / 4)
        cellHeight: 198
        clip: true
        keyNavigationEnabled: false
        cacheBuffer: 800
        topMargin: 6
        bottomMargin: 6
        boundsBehavior: Flickable.StopAtBounds
        // Counts, so that nothing is built anew when only a time changes.
        model: page.games.length
        delegate: Item {
            id: cell
            required property int index
            width: grid.cellWidth
            height: grid.cellHeight
            readonly property alias tile: tile
            GameTile {
                id: tile
                x: 3
                width: parent.width - 15
                height: parent.height - 12
                game: page.games[cell.index] ?? ({})
                selected: page.game.path !== undefined && game.path === page.game.path
                onChosen: {
                    page.chosen = game.path;
                    grid.at = cell.index;
                }
                onStarted: Games.start(game.path)
                onHeld: Games.set(game.path, "favourite", !game.favourite)
            }
        }
    }
    Panel {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: filters.bottom; topMargin: 6; bottom: parent.bottom; bottomMargin: 10 }
        width: 308
        visible: Games.list.length > 0
        Column {
            x: 16; y: 14
            width: parent.width - 32
            spacing: 8
            Heading { width: parent.width; text: page.game.title ?? ""; font.pixelSize: 22; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight }
            DeckText {
                width: parent.width
                color: Theme.quiet
                text: (page.game.consoleName ?? "") + (page.game.seconds > 59 ? ", " + qsTr("played for %1").arg(Fmt.duration(page.game.seconds)) : "")
            }
            Item { width: 1; height: 2 }
            component Line: Rectangle {
                id: line
                property string label
                property string value
                signal used
                width: parent.width
                height: 52
                radius: Theme.buttonRadius
                color: Theme.raised
                border.color: Theme.line
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: label + ", " + value
                Keys.onPressed: event => {
                    if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
                        event.accepted = true;
                        line.used();
                    }
                }
                DeckText { anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter } text: line.label; color: Theme.quiet; font.pixelSize: 15 }
                DeckText { anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter } text: line.value; font.pixelSize: 15; font.weight: Font.DemiBold }
                Tap {
                    onHit: {
                        line.forceActiveFocus();
                        line.used();
                    }
                }
            }
            Line {
                label: qsTr("Profile")
                value: page.profileName(page.game.profile ?? Prefs.gameProfile)
                onUsed: page.next("profile", ["quiet", "balanced", "turbo", "keep"], page.game.profile ?? Prefs.gameProfile)
            }
            Line {
                visible: Desk.alone || Session.simulated
                label: qsTr("Touch buttons")
                value: page.padName(page.game.pad ?? "auto")
                onUsed: page.next("pad", ["auto", "on", "off"], page.game.pad ?? "auto")
            }
            Line {
                visible: !page.game.cover && !Prefs.covers && page.game.console !== "arcade" && !place.visible
                label: qsTr("Cover")
                value: qsTr("Search")
                onUsed: page.confirmRequested(qsTr("Get covers?"), qsTr("They come from thumbnails.libretro.com, where RetroArch gets them from as well. The server learns the names of your games. New games get theirs by themselves, until you switch it off in the settings."), qsTr("Get them"), () => Prefs.covers = true)
            }
            Line {
                id: place
                visible: !!page.game.remote || !!page.game.source
                label: qsTr("Place")
                readonly property bool coming: !!page.game.remote && Transfers.current.name === page.game.path.split("/").pop()
                value: coming ? qsTr("is being fetched") : page.game.away ? (page.game.remote ? qsTr("NAS, away") : qsTr("Deck")) : page.game.remote ? qsTr("NAS, fetch") : qsTr("Deck, give back")
                onUsed: {
                    const game = page.game;
                    if (game.away || coming)
                        return;
                    if (game.remote)
                        page.offerRequested(qsTr("Fetch it to the deck?"), qsTr("%1 are copied to %2. The game stays on the NAS as well.").arg(Fmt.bytes(game.size)).arg(Games.home), qsTr("Fetch"), () => Games.fetch(game.path));
                    else
                        page.confirmRequested(qsTr("Give it back?"), qsTr("The copy on the deck is deleted. The game on the NAS and what you have saved stay."), qsTr("Delete the copy"), () => Games.giveBack(game.path));
                }
            }
            Line {
                readonly property var players: Games.playersFor(page.game.console ?? "")
                label: qsTr("Runs with")
                value: (players.find(p => p.id === page.game.player) ?? players[0])?.name ?? qsTr("nothing yet")
                onUsed: {
                    if (players.length > 1)
                        page.next("player", players.map(p => p.id), page.game.player || players[0].id);
                    else if (players.length === 0)
                        Games.start(page.game.path);
                }
            }
        }
        DeckButton {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
            height: 58
            primary: true
            fontSize: 18
            icon: "play"
            enabled: page.game.path !== undefined
            text: Games.running.path === page.game.path && page.game.path ? qsTr("Runs already") : qsTr("Play")
            onClicked: Games.start(page.game.path)
        }
    }
    function next(key: string, values: var, now: string): void {
        Games.set(game.path, key, values[(values.indexOf(now) + 1) % values.length]);
    }
    function profileName(id: string): string { return id === "keep" ? qsTr("as it is") : Fmt.profile(id); }
    function padName(id: string): string { return id === "on" ? qsTr("Always") : id === "off" ? qsTr("Never") : qsTr("Without controller"); }

    // Nothing there yet.
    Column {
        anchors { centerIn: parent; verticalCenterOffset: -20 }
        width: 560
        spacing: 14
        visible: Games.list.length === 0 && !Games.looking
        Glyph { anchors.horizontalCenter: parent.horizontalCenter; name: "game"; tone: Theme.accent; size: 54 }
        Heading { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: qsTr("No games yet"); font.pixelSize: 24 }
        DeckText {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            lineHeight: 1.25
            color: Theme.quiet
            text: qsTr("Put your games into folders named after their console, such as %1. Pictures with the same name next to them become covers, PSP games bring their own.").arg(Games.home + "/PSP")
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 10
            DeckButton { height: 52; primary: true; text: qsTr("Create the folders"); onClicked: Games.makeFolders() }
            DeckButton { height: 52; text: qsTr("Get emulators"); onClicked: page.openRequested("catalog") }
        }
    }
}
