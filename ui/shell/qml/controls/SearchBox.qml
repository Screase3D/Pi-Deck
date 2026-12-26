import QtQuick
import PiDeck

// One line that finds everything: programs, windows, games, pages, settings,
// projects and files. It also does sums and runs commands.
Item {
    id: box

    property bool shown: false
    property int at: 0
    // `id` and `label` of every page.
    property var pages: []
    signal closed
    // Nothing was chosen, or something that does not need Pi-Deck in front.
    signal dismissed
    // `kind` and `value` of what was chosen, see `take` in Main.qml.
    signal chosen(string kind, var value)

    function open(): void {
        field.text = "";
        at = 0;
        shown = true;
        opacity = 1;
        field.input.forceActiveFocus();
        Projects.refresh();
        if (Prefs.recentFiles)
            Finder.recall(Prefs.openedFiles);
    }
    function finish(): void {
        shown = false;
        opacity = 0;
        Finder.look("");
        closed();
    }
    function close(): void {
        if (!shown)
            return;
        finish();
        dismissed();
    }
    function pick(entry: var): void {
        if (!entry)
            return;
        finish();
        // Only the program in front can fill the clipboard, but a picture
        // should show the other one.
        if (entry.kind === "result")
            chosen(entry.kind, entry.value);
        if (entry.quiet)
            dismissed();
        if (entry.kind !== "result")
            chosen(entry.kind, entry.value);
    }

    readonly property string query: field.text.trim()
    onQueryChanged: {
        at = 0;
        Finder.look(query.startsWith(">") || result !== "" ? "" : query);
    }
    readonly property string result: Finder.calculate(query)
    // "timer 10 pizza", "timer 1:30" or "alarm 7:15".
    readonly property var clock: {
        const words = query.toLowerCase();
        const timer = /^(?:timer|countdown)\s+(\d{1,3})(?::(\d{2}))?\s*(s|sec|sek|m|min|h|std)?(?:\s+(.*))?$/.exec(words);
        if (timer) {
            const unit = /^h|std/.test(timer[3] ?? "") ? 3600 : /^s/.test(timer[3] ?? "") && timer[3] !== "std" ? 1 : 60;
            const seconds = timer[2] !== undefined ? Number(timer[1]) * 60 + Number(timer[2]) : Number(timer[1]) * unit;
            const label = timer[4] ? query.slice(query.length - timer[4].length) : "";
            if (seconds > 0)
                return { kind: "timer", value: { seconds: seconds, label: label }, icon: "timer", label: qsTr("Timer of %1").arg(Fmt.countdown(seconds)) + (label ? " · " + label : ""), detail: qsTr("Start it now"), quiet: true };
        }
        const alarm = /^(?:alarm|wecker)\s+(\d{1,2})(?:[:.](\d{2}))?$/.exec(words);
        if (alarm && Number(alarm[1]) < 24 && Number(alarm[2] ?? 0) < 60) {
            const time = alarm[1].padStart(2, "0") + ":" + (alarm[2] ?? "00");
            return { kind: "alarm", value: time, icon: "alarm", label: qsTr("Alarm at %1").arg(time), detail: qsTr("Rings once"), quiet: true };
        }
        return null;
    }

    // What can be done without looking for it on a page. `quiet` ones lead back
    // to the program that was in front.
    readonly property var actions: [
        { kind: "do", value: "picture", icon: "camera", label: qsTr("Take a picture of the screen"), words: qsTr("screenshot photo"), quiet: true },
        { kind: "do", value: "film", icon: Recorder.running ? "stop" : "video", label: Recorder.running ? qsTr("Stop the recording") : qsTr("Record the screen"), words: qsTr("video film clip capture"), quiet: true },
        { kind: "do", value: "mute", icon: "sound-off", label: Audio.muted ? qsTr("Sound on") : qsTr("Mute the sound"), words: qsTr("silent volume quiet"), quiet: true },
        { kind: "do", value: "wifi", icon: "wifi", label: Network.wifiOn ? qsTr("Switch Wi-Fi off") : qsTr("Switch Wi-Fi on"), words: qsTr("wlan network internet"), quiet: true },
        { kind: "do", value: "bluetooth", icon: "bluetooth", label: Bluetooth.on ? qsTr("Switch Bluetooth off") : qsTr("Switch Bluetooth on"), words: qsTr("headphones controller"), quiet: true },
        { kind: "do", value: "night", icon: "moon", label: Prefs.nightLight === "off" ? qsTr("Switch the night light on") : qsTr("Switch the night light off"), words: qsTr("warm colours eyes"), quiet: true },
        { kind: "do", value: "values", icon: "gauge", label: Prefs.overlay ? qsTr("Hide the readings") : qsTr("Show readings over programs"), words: qsTr("overlay temperature fps"), quiet: true },
        { kind: "do", value: "bar", icon: "minus", label: Prefs.bar ? qsTr("Hide the bar") : qsTr("Show the bar over programs"), words: qsTr("panel taskbar clock time workspaces"), quiet: true },
        { kind: "do", value: "cutout", icon: "crop", label: qsTr("Cut something out of the screen"), words: qsTr("screenshot picture region draw mark hide"), quiet: true },
        { kind: "do", value: "today", icon: "calendar", label: qsTr("Day, weather and timers"), words: qsTr("calendar date alarm clock month forecast rain") },
        { kind: "do", value: "spaces", icon: "grid", label: qsTr("Show all workspaces"), words: qsTr("overview windows desktops move") },
        { kind: "do", value: "keys", icon: "keyboard", label: qsTr("Show all keys"), words: qsTr("shortcuts help") },
        { kind: "do", value: "later", icon: "timer", label: qsTr("Switch off later"), words: qsTr("sleep timer shutdown") },
        { kind: "do", value: "terminal", icon: "terminal", label: qsTr("Open a terminal"), words: qsTr("console shell command") },
        { kind: "profile", value: "quiet", icon: "gauge", label: qsTr("Profile %1").arg(Fmt.profile("quiet")), words: qsTr("silent slow cool"), quiet: true },
        { kind: "profile", value: "balanced", icon: "gauge", label: qsTr("Profile %1").arg(Fmt.profile("balanced")), words: qsTr("normal standard"), quiet: true },
        { kind: "profile", value: "turbo", icon: "gauge", label: qsTr("Profile %1").arg(Fmt.profile("turbo")), words: qsTr("fast power performance"), quiet: true },
        { kind: "power", value: "off", icon: "power", label: qsTr("Switch off"), words: qsTr("shutdown") },
        { kind: "power", value: "restart", icon: "restart", label: qsTr("Restart"), words: qsTr("reboot") },
        { kind: "power", value: "logout", icon: "logout", label: qsTr("Log out"), words: qsTr("desktop session") },
        { kind: "do", value: "look", icon: Theme.bright ? "moon" : "sun", label: Theme.bright ? qsTr("Dark look") : qsTr("Bright look"), words: qsTr("theme light dark bright colours"), quiet: true }
    ].concat(Tunnels.list.length > 0 ? [{ kind: "do", value: "tunnel", icon: "lock", label: (Tunnels.list[0].on ? qsTr("Switch the tunnel %1 off") : qsTr("Switch the tunnel %1 on")).arg(Tunnels.list[0].name), words: qsTr("vpn wireguard home"), quiet: true }] : [], Desk.alone && Session.canLock() ? [{ kind: "power", value: "lock", icon: "lock", label: qsTr("Lock"), words: qsTr("password keep out") }] : [], Desk.alone ? [{ kind: "power", value: "screen", icon: "screen-off", label: qsTr("Screen off"), words: qsTr("dark display"), quiet: true }, { kind: "do", value: "clips", icon: "paste", label: qsTr("Clipboard"), words: qsTr("copied paste history") }, { kind: "do", value: "signs", icon: "smile", label: qsTr("Emojis and characters"), words: qsTr("smiley symbol special sign euro arrow") }] : [])
    readonly property var settings: [
        { value: "look", icon: "palette", label: qsTr("Look"), words: qsTr("colour language animations") },
        { value: "start", icon: "home", label: qsTr("Start page"), words: qsTr("background picture order") },
        { value: "display", icon: "display", label: qsTr("Display"), words: qsTr("screen resolution scaling rotate night light brightness") },
        { value: "rest", icon: "lock", label: qsTr("Lock and rest"), words: qsTr("lock screen picture background clock screensaver dim password off") },
        { value: "sound", icon: "sound", label: qsTr("Sound"), words: qsTr("volume headphones speaker microphone") },
        { value: "bluetooth", icon: "bluetooth", label: qsTr("Bluetooth"), words: qsTr("pair headphones controller") },
        { value: "input", icon: "keyboard", label: qsTr("Keyboard, mouse"), words: qsTr("layout touchpad pointer speed scroll") },
        { value: "games", icon: "game", label: qsTr("Games"), words: qsTr("pause profile emulator resolution ppsspp retroarch") },
        { value: "control", icon: "touch", label: qsTr("Controls"), words: qsTr("controller pointer first page") },
        { value: "edge", icon: "power", label: qsTr("Edge and button"), words: qsTr("quick menu handle power button swipe") },
        { value: "tiles", icon: "more", label: qsTr("Quick menu"), words: qsTr("switches tiles arrange") },
        { value: "programs", icon: "grid", label: qsTr("Programs"), words: qsTr("standard browser autostart editor") },
        { value: "messages", icon: "bell", label: qsTr("Messages"), words: qsTr("notifications quiet") },
        { value: "warnings", icon: "warning", label: qsTr("Warnings"), words: qsTr("temperature heat voltage") },
        { value: "assistant", icon: "assistant", label: qsTr("Assistant"), words: qsTr("claude model rights") },
        { value: "backup", icon: "archive", label: qsTr("Backup"), words: qsTr("save restore nas usb saved games") },
        { value: "deck", icon: "deck", label: qsTr("Deck"), words: qsTr("session login desktop hostname") },
        { value: "system", icon: "refresh", label: "Pi-Deck", words: qsTr("update version automatic") },
        { value: "about", icon: "info", label: qsTr("About"), words: qsTr("licence version ip address") }
    ].filter(s => s.value !== "input" || Desk.alone)
    readonly property var pageWords: ({
        clock: qsTr("overclock voltage gpu ram ssd nvme pcie gen 2 gen 3 usb 4k"), fan: qsTr("cooling curve noise"), power: qsTr("watt energy power bank profile"), tweaks: qsTr("optimise tweaks zram swap wifi latency bootloader"),
        monitor: qsTr("temperature load cpu"), processes: qsTr("quit task manager"), network: qsTr("wlan wifi internet ip address"), tunnel: qsTr("vpn wireguard home on the road"),
        storage: qsTr("disk space clean up nvme"), updates: qsTr("upgrade packages system"), catalog: qsTr("install program store"), tidy: qsTr("uninstall remove programs packages clean up bloat"), services: qsTr("systemd daemon autostart background docker switch off"),
        history: qsTr("journal undo changes"), colours: qsTr("contrast gamma saturation pale washed out hdmi levels black"), layouts: qsTr("touch buttons gamepad psp"), games: qsTr("library roms emulator"), stream: qsTr("moonlight pc steam sunshine geforce"),
        files: qsTr("folder nas usb trash"), transfer: qsTr("handy upload receive send qr airdrop"), remote: qsTr("vnc browser touchpad keyboard controller phone pc desktop screen share"), projects: qsTr("code git github"), check: qsTr("problem diagnosis"), selftest: qsTr("test hardware report works broken"), chat: qsTr("ai claude ask")
    })

    // How well a name fits, 0 for not at all. Every word has to be found.
    function rate(name: string, words: string, parts: var): int {
        const low = name.toLowerCase(), others = words.toLowerCase();
        let sum = 0;
        for (const part of parts) {
            const place = low.indexOf(part);
            if (place === 0)
                sum += 100;
            else if (place > 0)
                sum += /[\s\-_.:(]/.test(low[place - 1]) ? 75 : 45;
            else if (others.startsWith(part) || others.includes(" " + part))
                sum += 40;
            else
                return 0;
        }
        return sum / parts.length + (low.length === parts.join(" ").length ? 20 : 0);
    }
    readonly property var entries: {
        if (!shown)
            return [];
        if (query.startsWith(">")) {
            const line = query.slice(1).trim();
            return [{ kind: "line", value: line, icon: "terminal", label: line || qsTr("Type a command"), detail: qsTr("Run in a terminal"), idle: line === "" }];
        }
        const parts = query.toLowerCase().split(/\s+/).filter(p => p !== "");
        const found = [];
        const add = (entry, name, words, bonus) => {
            const value = parts.length === 0 ? bonus : rate(name, words, parts);
            if (value > 0)
                found.push(Object.assign({ score: value + (parts.length ? bonus : 0) }, entry));
        };
        Desk.windows.forEach((w, i) => {
            const program = Programs.of(w.program, w.app);
            const name = program.name ?? w.title ?? w.app;
            add({ kind: "window", value: w.id, picture: program, icon: "grid", label: name, detail: w.title && w.title !== name ? w.title : qsTr("Open window") }, name + " " + (w.title ?? ""), "", 30 - i);
        });
        const recent = Prefs.recent;
        for (const p of Programs.list) {
            const last = recent.indexOf(p.id);
            if (parts.length === 0 && (last < 0 || last > 5 || Desk.windows.some(w => w.program === p.id)))
                continue;
            add({ kind: "program", value: p.id, picture: p, icon: "grid", label: p.name, detail: p.comment || qsTr("Program") }, p.name, p.comment ?? "", 20 - (last < 0 ? 12 : Math.min(last, 10)));
        }
        if (parts.length > 0) {
            for (const g of Games.list)
                add({ kind: "game", value: g.path, icon: "game", label: g.title, detail: g.consoleName }, g.title, g.consoleName, 8);
            for (const h of Streams.hosts)
                for (const a of h.apps)
                    add({ kind: "stream", value: { host: h.id, app: a.name }, icon: "display", label: a.name, detail: qsTr("on %1").arg(h.name) }, a.name, h.name, 6);
            for (const p of Projects.list)
                add({ kind: "project", value: p.path, icon: "code", label: p.name, detail: qsTr("Project") }, p.name, "git", 7);
            for (const a of actions)
                add(Object.assign({ detail: qsTr("Do it now") }, a), a.label, a.words, 4);
            for (const s of settings)
                add({ kind: "settings", value: s.value, icon: s.icon, label: s.label, detail: qsTr("Setting") }, s.label, s.words, 2);
            for (const p of pages)
                add({ kind: "page", value: p.id, icon: "forward", label: p.label, detail: p.area }, p.label, pageWords[p.id] ?? "", 5);
            Finder.files.forEach((f, i) => found.push({ kind: "file", value: f, icon: f.folder ? "folder" : "file", label: f.name, detail: f.place, score: 38 - i }));
        }
        // Those used last, also from places the search does not look through.
        const seen = Finder.files.map(f => f.path);
        (Prefs.recentFiles ? Finder.recent : []).slice(0, parts.length === 0 ? 4 : 20).forEach((f, i) => {
            if (!seen.includes(f.path))
                add({ kind: "file", value: f, icon: "clock", label: f.name, detail: f.place }, f.name, f.place, parts.length === 0 ? 4 - i : 6);
        });
        found.sort((a, b) => b.score - a.score);
        const best = found.slice(0, 12);
        if (clock)
            best.unshift(clock);
        if (result !== "")
            best.unshift({ kind: "result", value: result, icon: "plus", label: "= " + result, detail: qsTr("Copy the result") , quiet: true });
        if (result === "" && parts.length > 0)
            best.push({ kind: "store", value: query, icon: "download", label: qsTr("Find the program “%1”").arg(query), detail: qsTr("Debian and Flathub") },
                      { kind: "web", value: query, icon: "globe", label: qsTr("Search the web for “%1”").arg(query), detail: "" });
        return best;
    }
    onEntriesChanged: if (at >= entries.length) at = 0

    Keys.onPressed: event => {
        const last = entries.length - 1;
        switch (event.key) {
        case Qt.Key_Down: at = at >= last ? 0 : at + 1; break;
        case Qt.Key_Up: at = at <= 0 ? Math.max(0, last) : at - 1; break;
        case Qt.Key_PageDown: at = Math.min(last, at + 5); break;
        case Qt.Key_PageUp: at = Math.max(0, at - 5); break;
        default: return;
        }
        event.accepted = true;
        list.positionViewAtIndex(at, ListView.Contain);
    }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: 0.88 }
    MouseArea { anchors.fill: parent; enabled: box.shown; onClicked: box.close() }

    Panel {
        anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 28 - 14 * (1 - box.opacity) }
        width: 720
        height: Math.min(544, head.height + (box.entries.length > 0 ? list.contentHeight + 12 : 0) + tips.height)
        clip: true
        MouseArea { anchors.fill: parent }
        Item {
            id: head
            width: parent.width
            height: 68
            Glyph { id: lens; anchors { left: parent.left; leftMargin: 22; verticalCenter: parent.verticalCenter } name: "search"; tone: Theme.accent; size: 26 }
            TextField {
                id: field
                objectName: "searchField"
                anchors { left: lens.right; leftMargin: 0; right: keys.left; verticalCenter: parent.verticalCenter }
                color: "transparent"
                border.width: 0
                input.font.pixelSize: 21
                // The marked line shows where the user is, not a frame.
                input.activeFocusOnTab: false
                placeholder: qsTr("Search, 3*7, 5 inch in cm or > command")
                onAccepted: { if (!(box.entries[box.at]?.idle)) box.pick(box.entries[box.at]); }
            }
            DeckButton {
                id: keys
                anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                width: Desk.alone ? 48 : 0
                visible: Desk.alone
                padding: 0
                icon: "keyboard"
                color: "transparent"
                border.width: 0
                activeFocusOnTab: false
                Accessible.name: qsTr("Keyboard on the screen")
                onClicked: Desk.keyboard = !Desk.keyboard
            }
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line; visible: box.entries.length > 0 }
        }
        ListView {
            id: list
            anchors { left: parent.left; right: parent.right; margins: 8; top: head.bottom; topMargin: 6; bottom: tips.top; bottomMargin: 6 }
            clip: true
            keyNavigationEnabled: false
            interactive: contentHeight > height
            boundsBehavior: Flickable.StopAtBounds
            cacheBuffer: 1000
            model: box.entries
            delegate: Item {
                id: row
                required property var modelData
                required property int index
                readonly property bool selected: index === box.at
                width: list.width
                height: 54
                Accessible.role: Accessible.ListItem
                Accessible.name: modelData.label
                Accessible.selected: selected
                Rectangle { anchors.fill: parent; radius: Theme.buttonRadius; color: Theme.raised; border.color: Theme.accent; visible: row.selected }
                ProgramIcon {
                    anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter }
                    width: 30; height: 30
                    visible: !!row.modelData.picture?.name
                    program: row.modelData.picture ?? ({})
                    ink: Theme.text
                }
                Glyph {
                    anchors { left: parent.left; leftMargin: 17; verticalCenter: parent.verticalCenter }
                    visible: !row.modelData.picture?.name
                    name: row.modelData.icon
                    tone: row.selected ? Theme.accent : Theme.quiet
                    size: 24
                }
                DeckText {
                    id: label
                    anchors { left: parent.left; leftMargin: 60; verticalCenter: parent.verticalCenter }
                    width: Math.min(implicitWidth, detail.text ? row.width * 0.52 : row.width - 80)
                    text: row.modelData.label
                    font.pixelSize: 17
                    font.weight: Font.DemiBold
                }
                DeckText {
                    id: detail
                    anchors { left: label.right; leftMargin: 14; right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
                    horizontalAlignment: Text.AlignRight
                    text: row.modelData.detail ?? ""
                    color: Theme.quiet
                    font.pixelSize: 14
                }
                Tap { enabled: !row.modelData.idle; onHit: box.pick(row.modelData) }
            }
        }
        Item {
            id: tips
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            height: 40
            Row {
                anchors { left: parent.left; leftMargin: 20; verticalCenter: parent.verticalCenter }
                spacing: 20
                KeyHint { key: "↑ ↓"; label: qsTr("Choose") }
                KeyHint { key: "Enter"; label: qsTr("Open") }
                KeyHint { key: "Esc"; label: qsTr("Close") }
            }
        }
    }
}
