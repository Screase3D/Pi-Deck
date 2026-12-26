import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal confirmRequested(string title, string text, string action, var callback)
    signal inputRequested(var question, var callback)
    signal formRequested(var question, var callback)
    signal menuRequested(string title, string text, var entries, var callback, var refused)
    signal noticeRequested(string text)
    signal toldRequested(string text)
    signal openRequested(string id)
    signal editRequested(string path)
    readonly property var hints: folder.trash ? [
        { key: "Enter", label: qsTr("Choose") },
        { key: "Tab", label: qsTr("Other side") },
        { key: "Esc", label: qsTr("Back") }
    ] : [
        { key: "Enter", label: qsTr("Open") },
        { key: "␣", label: qsTr("Choose") },
        { key: "F5", label: qsTr("Copy") },
        { key: "F6", label: qsTr("Move") },
        { key: "Del", label: qsTr("Trash") },
        { key: "⌫", label: qsTr("Up") }
    ]
    readonly property string note: ""
    readonly property Item entry: here.entry
    // The row that had the focus may be gone, renamed or not there yet.
    function land(): void { here.land(); }
    // Tab goes to the other side instead of the next page.
    function tab(back: bool): void {
        rightSide = !rightSide;
        land();
    }

    property bool rightSide: false
    readonly property FilePane here: rightSide ? right : left
    readonly property FilePane there: rightSide ? left : right
    readonly property Folder folder: here.folder
    // What a command is about: the chosen ones, or the row with the focus.
    readonly property var job: Transfers.current

    onShownChanged: {
        if (!shown)
            return;
        Daemon.loadShares();
        left.folder.refresh();
        right.folder.refresh();
    }
    Component.onCompleted: {
        left.path = Prefs.paneLeft || Places.home;
        right.path = Prefs.paneRight || Places.home;
    }
    Component.onDestruction: remember()
    function remember(): void {
        Prefs.paneLeft = left.folder.trash ? "" : left.path;
        Prefs.paneRight = right.folder.trash ? "" : right.path;
    }

    // All places with a path, the most specific one names what the pane shows.
    readonly property var places: [{ id: "home", icon: "home", label: qsTr("Home"), path: Places.home }]
        .concat(Places.folders.map(f => ({ id: f.id, icon: f.icon, label: folderNames[f.id], path: f.path })))
        .concat([{ id: "trash", icon: "trash", label: qsTr("Trash"), path: "trash:/" }, { id: "root", icon: "drive", label: qsTr("Whole system"), path: "/" }])
        .concat(Drives.list.map(d => ({ id: d.id, icon: d.kind === "card" ? "chip" : "usb", label: d.name, path: d.path, size: d.size, drive: true, busy: d.busy })))
        .concat(Daemon.shares.map(s => ({ id: s.id, icon: "server", label: s.name, path: s.path, share: true, host: s.host })))
    readonly property var folderNames: ({
        desktop: qsTr("Desktop"), documents: qsTr("Documents"), downloads: qsTr("Downloads"), pictures: qsTr("Pictures"), music: qsTr("Music"), videos: qsTr("Videos")
    })
    function placeOf(path: string): var {
        let best = null;
        for (const place of places) {
            const fits = place.path && (path === place.path || path.startsWith(place.path === "/" ? "/" : place.path + "/"));
            if (fits && (!best || place.path.length > best.path.length))
                best = place;
        }
        return best;
    }
    function titleOf(path: string): string {
        const place = placeOf(path);
        if (!place)
            return path;
        if (place.path === "/")
            return path;
        return place.label + path.slice(place.path.length);
    }
    function goUp(pane: FilePane): void {
        const path = pane.path;
        if (path === "/" || path === "trash:/") {
            showPlaces(pane);
            return;
        }
        // Nobody wants to end up in /media by accident.
        const place = placeOf(path);
        if (place && (place.share || place.drive) && place.path === path) {
            showPlaces(pane);
            return;
        }
        const cut = path.lastIndexOf("/");
        pane.enter(path.slice(0, cut) || "/", path.slice(cut + 1));
    }
    function showPlaces(pane: FilePane): void {
        const line = (p, detail, extra) => ({ id: p.id, icon: p.icon, label: p.label, detail: detail, extra: extra, marked: placeOf(pane.path)?.id === p.id });
        if (Prefs.recentFiles)
            Finder.recall(Prefs.openedFiles);
        const drives = places.filter(p => p.drive), shares = places.filter(p => p.share);
        let entries = places.filter(p => !p.drive && !p.share).map(p => line(p));
        if (Prefs.recentFiles)
            entries.push({ id: "recent", icon: "clock", label: qsTr("Used last") });
        if (drives.length > 0)
            entries = entries.concat([{ heading: true, label: qsTr("Plugged in") }],
                drives.map(d => line(d, Fmt.bytes(d.size), d.path ? { icon: "eject", label: qsTr("Eject %1").arg(d.label), id: "eject:" + d.id } : undefined)));
        entries = entries.concat([{ heading: true, label: qsTr("In the network") }],
            shares.map(s => line(s, s.host, { icon: "close", label: qsTr("Remove %1").arg(s.label), id: "remove:" + s.id })),
            [{ id: "add", icon: "plus", label: qsTr("Connect a NAS") }]);
        menuRequested(qsTr("Places"), "", entries, id => {
            if (id === "add")
                askForShare({}, "");
            else if (id === "recent")
                Qt.callLater(showRecent);
            else if (id.startsWith("eject:"))
                eject(id.slice(6));
            else if (id.startsWith("remove:"))
                removeShare(id.slice(7));
            else
                visit(pane, places.find(p => p.id === id));
        }, null);
    }
    // From any folder. Choosing one opens it.
    function showRecent(): void {
        const files = Finder.recent;
        menuRequested(qsTr("Used last"), files.length === 0 ? qsTr("Files you open show up here.") : "",
            files.map(f => ({ id: f.path, icon: "file", label: f.name, detail: f.place })), path => Programs.open(path), null);
    }
    property FilePane waiting: null
    function visit(pane: FilePane, place: var): void {
        if (place.drive && !place.path) {
            waiting = pane;
            Drives.mount(place.id);
        } else {
            pane.enter(place.path);
        }
    }
    function eject(id: string): void {
        const path = places.find(p => p.id === id)?.path;
        for (const pane of [left, right]) {
            if (path && (pane.path + "/").startsWith(path + "/"))
                pane.enter(Places.home);
        }
        Drives.eject(id);
    }
    Connections {
        target: Drives
        function onMounted(id: string, name: string, path: string, asked: bool): void {
            if (page.waiting && asked)
                page.waiting.enter(path);
            page.waiting = null;
        }
        function onFailed(name: string, error: string): void { page.waiting = null; }
    }

    // ------------------------------------------------------------ NAS

    property var wish: null
    function askForShare(values: var, problem: string): void {
        formRequested({
            title: qsTr("Connect a NAS"), action: qsTr("Connect"), problem: problem,
            text: qsTr("The deck connects by itself when you look into the folder. Only the system keeps the password."),
            fields: [
                { id: "host", label: qsTr("Computer"), placeholder: qsTr("Name or address, such as 192.168.1.20"), value: values.host },
                { id: "name", label: qsTr("Folder"), placeholder: qsTr("What the shared folder is called"), value: values.name },
                { id: "user", label: qsTr("User"), placeholder: qsTr("Empty if open to everybody"), value: values.user, optional: true },
                { id: "password", label: qsTr("Password"), secret: true, optional: true }
            ]
        }, answer => {
            wish = { host: answer.host, name: answer.name, user: answer.user };
            connecting = true;
            Daemon.addShare(answer);
        });
    }
    property bool connecting: false
    Connections {
        target: Daemon
        function onShareAdded(id: string): void {
            page.connecting = false;
            // Wherever the user is by now, it only opens where it was asked for.
            page.arriving = id;
        }
        function onSharesChanged(): void {
            const share = Daemon.shares.find(s => s.id === page.arriving);
            if (share) {
                page.arriving = "";
                page.here.enter(share.path);
            }
        }
        function onShareFailed(reason: string): void {
            page.connecting = false;
            page.askForShare(page.wish, reason === "password" ? qsTr("The user or the password is wrong.") : reason === "missing" ? qsTr("This computer has no such shared folder.")
                : reason === "unreachable" ? qsTr("This computer does not answer.") : reason);
        }
    }
    property string arriving
    function removeShare(id: string): void {
        const share = places.find(p => p.id === id);
        confirmRequested(qsTr("Remove %1?").arg(share.label), qsTr("The files stay on %1. The deck forgets the password.").arg(share.host), qsTr("Remove"), () => {
            for (const pane of [left, right]) {
                if ((pane.path + "/").startsWith(share.path + "/"))
                    pane.enter(Places.home);
            }
            Daemon.removeShare(id);
        });
    }

    // -------------------------------------------------------- commands

    function subject(): var {
        if (folder.chosen > 0)
            return folder.chosenPaths();
        const item = Navigator.keyboard ? focusedItem() : ({});
        return item.path ? [item.path] : [];
    }
    function focusedItem(): var {
        const focused = Window.activeFocusItem;
        return focused && Navigator.contains(here, focused) && focused.index !== undefined ? folder.at(focused.index) : ({});
    }
    function run(command: string): void {
        const paths = subject();
        const item = paths.length === 1 ? folder.at(folder.find(paths[0].split("/").pop())) : ({});
        switch (command) {
        case "copy":
        case "move":
            if (paths.length === 0 || there.folder.trash)
                return;
            if (!there.folder.writable) {
                noticeRequested(qsTr("Nothing can be written on the other side."));
                return;
            }
            command === "copy" ? Transfers.copy(paths, there.path) : Transfers.move(paths, there.path);
            folder.chooseNone();
            break;
        case "trash":
            if (paths.length === 0)
                return;
            if (folder.trash) {
                run("remove");
                return;
            }
            Transfers.trash(paths);
            folder.chooseNone();
            break;
        case "remove":
            if (paths.length === 0)
                return;
            confirmRequested(qsTr("Delete %n thing(s) for good?", "", paths.length), qsTr("There is no way back."), qsTr("Delete"), () => {
                Transfers.remove(paths);
                folder.chooseNone();
            });
            break;
        case "restore":
            Transfers.restore(paths);
            folder.chooseNone();
            break;
        case "rename":
            if (item.path)
                inputRequested({ title: qsTr("Rename"), action: qsTr("Rename"), value: item.name, placeholder: qsTr("Name") }, name => {
                    folder.chooseNone();
                    if (name !== item.name)
                        Transfers.rename(item.path, name);
                });
            break;
        case "games": {
            const place = paths[0] ?? here.path, known = Prefs.gameFolders.includes(place);
            Prefs.gameFolders = known ? Prefs.gameFolders.filter(f => f !== place) : Prefs.gameFolders.concat([place]);
            folder.chooseNone();
            toldRequested(known ? qsTr("The games in %1 are gone from the library").arg(place.split("/").pop()) : qsTr("The library looks into %1 as well").arg(place.split("/").pop()));
            break;
        }
        case "folder":
            inputRequested({ title: qsTr("New folder"), action: qsTr("Create"), placeholder: qsTr("Name") }, name => Transfers.makeFolder(folder.path, name));
            break;
        case "open":
            Programs.open(paths[0]);
            break;
        case "edit":
            editRequested(paths[0]);
            folder.chooseNone();
            break;
        case "background":
            page.hanging = true;
            Pictures.add("file://" + paths[0].split("/").map(encodeURIComponent).join("/"));
            folder.chooseNone();
            break;
        case "with":
            asking = paths[0];
            Programs.askSuitable(paths[0]);
            break;
        case "unpack":
            Transfers.unpack(paths[0]);
            folder.chooseNone();
            break;
        case "pack":
            Transfers.pack(paths);
            folder.chooseNone();
            break;
        case "terminal":
            Programs.openTerminal(folder.path);
            break;
        case "all":
            folder.chosen === folder.count ? folder.chooseNone() : folder.chooseAll();
            break;
        case "hidden":
            left.folder.hidden = right.folder.hidden = !folder.hidden;
            break;
        case "order":
            menuRequested(qsTr("Order"), "", [
                { id: "name", icon: "text", label: qsTr("By name") }, { id: "time", icon: "clock", label: qsTr("Newest first") }, { id: "size", icon: "drive", label: qsTr("Largest first") }
            ].map(e => Object.assign(e, { marked: e.id === folder.order })), id => left.folder.order = right.folder.order = id, null);
            break;
        case "phone":
            Exchange.offer(paths);
            folder.chooseNone();
            openRequested("transfer");
            break;
        case "receive":
            openRequested("transfer");
            break;
        case "same":
            there.enter(here.path);
            break;
        }
    }
    function showMore(): void {
        const paths = subject(), one = paths.length === 1, some = paths.length > 0;
        const item = one ? folder.at(folder.find(paths[0].split("/").pop())) : ({});
        const entries = [];
        const add = (wanted, id, icon, label, danger = false) => { if (wanted) entries.push({ id: id, icon: icon, label: label, danger: danger }); };
        const bin = folder.trash;
        add(one && !item.folder && !bin, "open", "play", qsTr("Open"));
        add(one && !item.folder && !bin, "with", "grid", qsTr("Open with …"));
        const picture = one && !bin && !item.folder && item.kind === "image";
        add(picture && folder.writable, "edit", "crop", qsTr("Cut and draw"));
        add(picture, "background", "image", qsTr("Use as background"));
        add(one && !bin && folder.writable, "rename", "edit", qsTr("Rename"));
        add(one && !bin && folder.writable && Transfers.isArchive(paths[0]), "unpack", "archive", qsTr("Unpack here"));
        add(some && !bin && folder.writable, "pack", "archive", qsTr("Pack into a zip file"));
        add(some && !bin, "phone", "phone", qsTr("To the phone"));
        add(some && !bin, "remove", "trash", qsTr("Delete for good"), true);
        add(!some && !bin && folder.writable, "folder", "plus", qsTr("New folder"));
        const place = one && item.folder ? paths[0] : some ? "" : here.path;
        add(place !== "" && !bin && place !== Places.home && place !== "/", "games", "game", Prefs.gameFolders.includes(place) ? qsTr("No games in here any more") : qsTr("Look for games in here"));
        add(!some && !bin, "terminal", "terminal", qsTr("Terminal in this folder"));
        add(!some && !bin, "same", "copy", qsTr("Same folder on the other side"));
        add(folder.count > 0, "all", "check", folder.chosen === folder.count ? qsTr("Choose nothing") : qsTr("Choose everything"));
        add(!some && !bin, "receive", "phone", qsTr("Exchange with the phone"));
        add(!some, "order", "list", qsTr("Order"));
        add(!some && !bin, "hidden", "info", folder.hidden ? qsTr("Hide hidden files") : qsTr("Show hidden files"));
        menuRequested(some ? one ? item.name ?? "" : qsTr("%n chosen", "", paths.length) : here.title, "", entries, id => run(id), null);
    }
    // A picture is on its way to the start page.
    property bool hanging: false
    Connections {
        target: Pictures
        enabled: page.hanging
        function onAdded(name: string): void {
            page.hanging = false;
            Prefs.background = "own:" + name;
            toldRequested(qsTr("The start page has a new background"));
        }
        function onFailed(): void { page.hanging = false; }
    }
    property string asking
    Connections {
        target: Programs
        enabled: page.asking !== ""
        function onSuited(path: string, ids: var): void {
            const file = page.asking;
            page.asking = "";
            if (path !== file)
                return;
            const rest = Programs.list.filter(p => !ids.includes(p.id)).map(p => p.id);
            const line = id => ({ id: id, label: Programs.of(id, "").name ?? id, icon: "grid" });
            page.menuRequested(qsTr("Open with …"), file.split("/").pop(),
                ids.map(line).concat(rest.length ? [{ heading: true, label: qsTr("Other programs") }] : [], rest.map(line)), id => Programs.open(file, id), null);
        }
    }
    Connections {
        target: Transfers
        function onTouched(directory: string): void {
            for (const pane of [left, right]) {
                if (pane.path === directory || pane.folder.trash)
                    pane.folder.refresh();
            }
        }
        function onClashed(id: int, names: var): void {
            const text = names.length === 1 ? qsTr("%1 is already there.").arg(names[0]) : qsTr("%1 and %n more are already there.", "", names.length - 1).arg(names[0]);
            page.menuRequested(qsTr("What shall happen?"), text, [
                { id: "both", icon: "copy", label: qsTr("Keep both"), detail: qsTr("The new one gets a number") },
                { id: "replace", icon: "refresh", label: qsTr("Replace"), detail: qsTr("The old one is gone then"), danger: true },
                { id: "skip", icon: "forward", label: qsTr("Leave it out"), detail: qsTr("Only what is missing is copied") }
            ], answer => Transfers.resolve(id, answer), () => Transfers.stop(id));
        }
    }

    Keys.onPressed: event => {
        const commands = ({ [Qt.Key_F2]: "rename", [Qt.Key_F5]: "copy", [Qt.Key_F6]: "move", [Qt.Key_F7]: "folder", [Qt.Key_Delete]: "trash" });
        if (event.isAutoRepeat)
            return;
        if (commands[event.key]) {
            run(event.modifiers & Qt.ShiftModifier && event.key === Qt.Key_Delete ? "remove" : commands[event.key]);
        } else if (event.key === Qt.Key_Backspace) {
            goUp(here);
        } else if (event.key === Qt.Key_A && event.modifiers & Qt.ControlModifier) {
            run("all");
        } else if (event.key === Qt.Key_H && event.modifiers & Qt.ControlModifier) {
            run("hidden");
        } else if (event.key === Qt.Key_Escape && folder.chosen > 0) {
            folder.chooseNone();
        } else {
            return;
        }
        event.accepted = true;
    }

    component Side: FilePane {
        id: side
        property bool onRight: false
        width: (page.width - 2 * Theme.margin - Theme.gap) / 2
        anchors { top: parent.top; topMargin: 10; bottom: bar.top; bottomMargin: 10 }
        title: page.titleOf(path)
        active: page.rightSide === onRight
        onActivated: page.rightSide = onRight
        onPlacesRequested: page.showPlaces(side)
        onUpRequested: page.goUp(side)
        onOpened: path => Programs.open(path)
        onPathChanged: if (path && !folder.trash) Qt.callLater(page.remember)
    }
    Side { id: left; objectName: "leftPane"; anchors.left: parent.left; anchors.leftMargin: Theme.margin }
    Side { id: right; objectName: "rightPane"; onRight: true; anchors.right: parent.right; anchors.rightMargin: Theme.margin }

    Item {
        id: bar
        anchors { left: parent.left; right: parent.right; leftMargin: Theme.margin; rightMargin: Theme.margin; bottom: parent.bottom; bottomMargin: 8 }
        height: 52
        // What is being copied takes the place of the count.
        Item {
            anchors { left: parent.left; right: buttons.left; rightMargin: 16; top: parent.top; bottom: parent.bottom }
            DeckText {
                anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
                visible: page.job.id === undefined
                color: Theme.quiet
                text: page.connecting ? qsTr("Connecting …") : page.folder.chosen > 0
                    ? qsTr("%n chosen", "", page.folder.chosen) + (page.folder.chosenSize > 0 ? ", " + Fmt.bytes(page.folder.chosenSize) : "")
                    : qsTr("%n entries", "", page.folder.count)
            }
            Column {
                anchors { left: parent.left; right: stop.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
                visible: page.job.id !== undefined
                spacing: 7
                DeckText { width: parent.width; font.pixelSize: 14; font.weight: Font.Medium; elide: Text.ElideMiddle; text: Fmt.transfer(page.job) }
                SlashMeter { width: parent.width; height: 14; bars: 30; colors: [Theme.accent, Theme.accent, Theme.accent, Theme.accent]; value: Math.max(0, page.job.progress ?? 0) }
            }
            DeckButton {
                id: stop
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                visible: page.job.id !== undefined
                width: 48; height: 48
                padding: 0
                icon: "stop"
                Accessible.name: qsTr("Stop")
                onClicked: Transfers.stop(page.job.id)
            }
        }
        Row {
            id: buttons
            anchors { right: parent.right; top: parent.top; bottom: parent.bottom }
            spacing: 8
            readonly property bool some: page.folder.chosen > 0
            DeckButton { height: 52; icon: "more"; padding: 14; text: ""; Accessible.name: qsTr("More"); onClicked: page.showMore() }
            DeckButton { height: 52; visible: !page.folder.trash; enabled: buttons.some && page.folder.writable; text: qsTr("Trash"); onClicked: page.run("trash") }
            DeckButton { height: 52; visible: !page.folder.trash; enabled: buttons.some && page.folder.writable && !page.there.folder.trash; text: qsTr("Move"); onClicked: page.run("move") }
            DeckButton { height: 52; visible: !page.folder.trash; enabled: buttons.some && !page.there.folder.trash; primary: true; text: page.rightSide ? qsTr("Copy to the left") : qsTr("Copy to the right"); onClicked: page.run("copy") }
            DeckButton { height: 52; visible: page.folder.trash; enabled: buttons.some; danger: true; text: qsTr("Delete"); onClicked: page.run("remove") }
            DeckButton { height: 52; visible: page.folder.trash; enabled: buttons.some; primary: true; text: qsTr("Put back"); onClicked: page.run("restore") }
        }
    }
}
