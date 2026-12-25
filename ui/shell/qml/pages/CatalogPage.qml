import QtQuick
import PiDeck

// All programs there are: our own selection, those of Debian and Flathub.
Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal confirmRequested(string title, string text, string action, var callback)
    signal noticeRequested(string text)
    signal installRequested(string id)
    signal launchRequested(string id)
    // Set by the window: what waits for its turn.
    property var queue: []

    readonly property var hints: [
        { key: "Enter", label: sheet.shown ? qsTr("Choose") : qsTr("Show") },
        { key: "/", label: qsTr("Search") },
        { key: "Esc", label: qsTr("Back") }
    ]
    property string group: "new"
    readonly property bool german: Qt.locale().name.startsWith("de")
    readonly property bool searching: Store.words !== "" && field.text.trim().length > 1
    readonly property var groups: [
        { value: "new", label: qsTr("Discover"), icon: "star" },
        { value: "games", label: qsTr("Games"), icon: "game" },
        { value: "web", label: qsTr("Internet"), icon: "globe" },
        { value: "office", label: qsTr("Everyday"), icon: "edit" },
        { value: "media", label: qsTr("Media"), icon: "music" },
        { value: "code", label: qsTr("Code"), icon: "code" },
        { value: "tools", label: qsTr("Tools"), icon: "tools" },
        { value: "services", label: qsTr("Services"), icon: "server" },
        { value: "desktops", label: qsTr("Desktops"), icon: "display" }
    ]
    readonly property var titles: ({
        trending: qsTr("In demand right now"), popular: qsTr("Installed most"), fresh: qsTr("New at Flathub"), flathub: qsTr("Popular at Flathub"), debian: qsTr("Everything from Debian")
    })

    onShownChanged: {
        if (!shown)
            return;
        Store.look();
        if (Store.shelves.length === 0)
            Store.browse(group);
    }
    onGroupChanged: {
        sheet.close();
        field.text = "";
        Store.search("");
        if (shown)
            Store.browse(group);
        list.positionViewAtBeginning();
    }
    // Something was installed or removed.
    readonly property bool idle: (Daemon.appStatus.phase ?? "idle") === "idle"
    onIdleChanged: if (idle && shown) Store.refresh()

    // Called by the window, true if there was something to leave.
    function stepBack(): bool {
        if (sheet.close())
            return true;
        if (field.text !== "") {
            field.text = "";
            Store.search("");
            return true;
        }
        return false;
    }
    function startSearch(): void {
        while (sheet.close()) {}
        field.input.forceActiveFocus();
        field.input.selectAll();
    }
    function find(words: string): void {
        while (sheet.close()) {}
        field.text = words;
        Store.search(words);
        // Enter leads to the first one.
        Qt.callLater(() => field.input.forceActiveFocus());
    }

    function showForScreenshot(what: string): void {
        group = what === "games" ? "games" : "new";
        if (what === "games")
            return;
        if (what === "search")
            find("sk");
        else
            sheet.open(Store.shelves[0]?.programs.find(p => p.sources.length > 1) ?? card(Daemon.apps[0]));
    }

    // The card behind the open sheet.
    property Item origin: null

    // An app of our catalogue in the form of all others.
    function card(app: var): var {
        const known = Programs.list.find(p => p.id === String(app.pick ?? "").split(":")[1]);
        return {
            id: app.id, app: app.id, name: app.name, about: german ? app.de : app.en, icon: String(known?.icon ?? "") || Store.iconOf(app.pick ?? ""),
            by: "", sources: app.pick ? [{ pick: app.pick }] : []
        };
    }
    function fits(app: var, words: string): bool {
        return [app.name, app.de, app.en].some(t => t.toLowerCase().includes(words));
    }
    readonly property var rows: {
        const out = [];
        const seen = new Set();
        const wide = 3;
        const add = (title, programs, most) => {
            programs = programs.filter(p => !(p.sources ?? []).some(s => seen.has(s.pick)));
            if (most)
                programs = programs.slice(0, most);
            if (programs.length === 0)
                return;
            for (const program of programs) {
                for (const source of program.sources ?? [])
                    seen.add(source.pick);
            }
            out.push({ title: title, cards: [] });
            for (let i = 0; i < programs.length; i += wide)
                out.push({ title: "", cards: programs.slice(i, i + wide) });
        };
        if (searching) {
            const words = Store.words.toLowerCase();
            add(qsTr("From our selection"), Daemon.apps.filter(a => fits(a, words)).map(card));
            add(qsTr("Programs"), Store.found);
            add(qsTr("Other packages"), Store.packages);
        } else {
            add(qsTr("Our selection"), Daemon.apps.filter(a => a.group === group).map(card));
            for (const shelf of Store.shelves)
                add(titles[shelf.kind], shelf.programs, shelf.kind === "debian" ? 0 : group === "new" ? 9 : 24);
        }
        return out;
    }
    function wantedOf(app: var): string { return app.app ?? app.sources?.[0]?.pick ?? ""; }
    function isThere(app: var): bool {
        if (app.app !== undefined)
            return Daemon.apps.find(a => a.id === app.app)?.installed ?? false;
        return Store.stamp >= 0 && (app.sources ?? []).some(s => Store.has(s.pick));
    }

    Item {
        id: front
        anchors.fill: parent
        enabled: !sheet.shown
        opacity: sheet.shown ? 0 : 1
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: Theme.normal } }

        Column {
            id: areas
            x: Theme.margin
            y: 62
            width: 168
            spacing: 3
            Repeater {
                model: page.groups
                Rectangle {
                    id: area
                    required property var modelData
                    readonly property bool on: page.group === modelData.value && !page.searching
                    width: areas.width
                    height: 43
                    radius: Theme.buttonRadius
                    color: on ? Theme.raised : "transparent"
                    border.color: on ? Theme.line : "transparent"
                    activeFocusOnTab: true
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: modelData.label
                    Accessible.checked: on
                    Accessible.onPressAction: choose()
                    Keys.onReturnPressed: choose()
                    Keys.onEnterPressed: choose()
                    Keys.onSpacePressed: choose()
                    function choose(): void {
                        if (page.group === modelData.value) {
                            field.text = "";
                            Store.search("");
                        } else {
                            page.group = modelData.value;
                        }
                    }
                    Glyph {
                        id: mark
                        x: 12
                        anchors.verticalCenter: parent.verticalCenter
                        name: area.modelData.icon
                        tone: area.on ? Theme.accent : Theme.quiet
                        size: 20
                    }
                    DeckText {
                        anchors { left: mark.right; leftMargin: 11; right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
                        text: area.modelData.label
                        color: area.on ? Theme.text : Theme.quiet
                        font.weight: area.on ? Font.DemiBold : Font.Normal
                    }
                    Tap { onHit: { area.forceActiveFocus(); area.choose(); } }
                }
            }
        }

        TextField {
            id: field
            anchors { left: areas.right; leftMargin: Theme.gap; right: parent.right; rightMargin: Theme.margin }
            y: 62
            implicitHeight: 46
            placeholder: qsTr("Search all programs of Debian and Flathub")
            onEdited: Store.search(text)
            onAccepted: {
                Store.search(text);
                list.first?.forceActiveFocus();
            }
            Glyph {
                anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
                name: "search"
                tone: Theme.quiet
                size: 20
                visible: field.text === ""
            }
            DeckText {
                anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
                visible: Store.busy && field.text !== ""
                text: qsTr("Searching …")
                color: Theme.quiet
                font.pixelSize: 14
            }
        }
        ListView {
            id: list
            // The first card, for the way down from the words.
            property Item first: null
            anchors { left: field.left; leftMargin: -6; right: parent.right; rightMargin: Theme.margin - 6; top: field.bottom; topMargin: 8; bottom: parent.bottom }
            topMargin: 4
            bottomMargin: 14
            clip: true
            keyNavigationEnabled: false
            boundsBehavior: Flickable.StopAtBounds
            cacheBuffer: 900
            // Counts, so that the focus stays when something changes.
            model: page.rows.length
            header: note
            delegate: Item {
                id: line
                required property int index
                readonly property var row: page.rows[index] ?? ({ title: "", cards: [] })
                width: list.width
                height: row.title ? (index === 0 ? 34 : 46) : 98
                Heading {
                    x: 6
                    anchors { bottom: parent.bottom; bottomMargin: 9 }
                    visible: text !== ""
                    text: line.row.title
                    font.pixelSize: 17
                }
                Repeater {
                    model: line.row.cards.length
                    StoreCard {
                        required property int index
                        x: 6 + index * (width + 10)
                        width: (line.width - 32) / 3
                        height: 88
                        app: line.row.cards[index] ?? ({})
                        wanted: page.wantedOf(app)
                        installed: page.isThere(app)
                        waiting: page.queue.includes(wanted)
                        onActivated: { page.origin = this; sheet.open(app); }
                        Component.onCompleted: if (line.index === 1 && index === 0) list.first = this
                    }
                }
            }
        }
        // Why something is missing here, and what helps.
        Component {
            id: note
            Item {
                id: gap
                readonly property bool bare: Store.known === 0
                readonly property string why: page.group === "services" || page.group === "desktops" ? (page.group === "desktops" && !page.searching ? qsTr("A new desktop can be chosen on the login screen.") : "")
                    : page.group === "new" && !page.searching ? "" : bare ? qsTr("The descriptions of the programs in Debian are not here yet, about 10 MB.") : Store.offline ? qsTr("Flathub does not answer, only programs from Debian are shown.") : ""
                width: list.width
                height: why ? 56 : 0
                visible: height > 0
                DeckText {
                    anchors { left: parent.left; leftMargin: 6; right: fetch.visible ? fetch.left : parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                    text: gap.why
                    color: Theme.quiet
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    font.pixelSize: 15
                }
                DeckButton {
                    id: fetch
                    anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
                    visible: gap.bare && gap.why !== ""
                    enabled: Daemon.connected && page.idle && !page.fetching
                    text: page.fetching || !page.idle ? qsTr("Fetching …") : qsTr("Fetch")
                    implicitHeight: 44
                    onClicked: page.fetch()
                }
            }
        }
        DeckText {
            anchors.centerIn: list
            width: list.width - 80
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            visible: page.rows.length === 0
            color: Theme.quiet
            text: page.group === "new" && !page.searching && Store.offline ? qsTr("Flathub does not answer. Without the internet, the search finds what Debian has.") : page.searching ? (Store.busy ? "" : qsTr("Nothing is called “%1”.").arg(Store.words)) : Daemon.connected || page.group === "new" ? qsTr("One moment …") : qsTr("The system service does not answer.")
        }
    }

    // The descriptions come with the lists of apt, if somebody wants them there.
    property bool fetching: false
    property bool tried: false
    // Everything is there but the lists, so nobody has to be asked.
    readonly property bool onlyLists: shown && idle && Store.known === 0 && Store.stamp >= 0 && Store.has("apt:appstream")
    onOnlyListsChanged: {
        if (onlyLists && !tried) {
            tried = true;
            fetch();
        }
    }
    function fetch(): void {
        if (Store.has("apt:appstream")) {
            fetching = true;
            Daemon.previewUpgrade();
        } else {
            // Brings the other one along.
            installRequested("apt:apt-config-icons");
        }
    }
    Connections {
        target: Daemon
        function onUpgradePreviewed(): void {
            if (!page.fetching)
                return;
            page.fetching = false;
            Store.look();
        }
        function onFailed(): void { page.fetching = false; }
        function onAppFinished(id: string): void {
            if (id === "apt:apt-config-icons")
                Store.look();
        }
    }

    StoreSheet {
        id: sheet
        objectName: "sheet"
        anchors.fill: parent
        queue: page.queue
        onConfirmRequested: (title, text, action, callback) => page.confirmRequested(title, text, action, callback)
        onNoticeRequested: text => page.noticeRequested(text)
        onInstallRequested: id => page.installRequested(id)
        onLaunchRequested: id => page.launchRequested(id)
        onClosed: Qt.callLater(() => (page.origin ?? list.first)?.forceActiveFocus())
    }
}
