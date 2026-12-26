import QtQuick
import QtQuick.Window
import PiDeck

Window {
    id: window

    width: 1024
    height: 600
    minimumWidth: 640
    minimumHeight: 375
    visible: false
    color: Theme.ground
    title: "Pi-Deck"

    readonly property var areas: [
        { id: "start", label: qsTr("Start"), pages: [{ id: "start", label: qsTr("Start") }] },
        { id: "games", label: qsTr("Games"), pages: [{ id: "games", label: qsTr("Library") }, { id: "stream", label: qsTr("Streaming") }, { id: "layouts", label: qsTr("Touch buttons") }] },
        { id: "apps", label: qsTr("Programs"), pages: [{ id: "apps", label: qsTr("Installed") }, { id: "catalog", label: qsTr("Discover") }, { id: "tidy", label: qsTr("Tidy up") }].concat(Wine.installed ? [{ id: "windows", label: "Windows" }] : []) },
        { id: "files", label: qsTr("Files"), pages: [{ id: "files", label: qsTr("Files") }, { id: "transfer", label: qsTr("Phone") }] },
        { id: "code", label: qsTr("Code"), pages: [{ id: "projects", label: qsTr("Projects") }] },
        { id: "tuning", label: qsTr("Tuning"), pages: [{ id: "clock", label: qsTr("Clock") }, { id: "fan", label: qsTr("Fan") }, { id: "power", label: qsTr("Power") }, { id: "tweaks", label: qsTr("Optimise") }, { id: "services", label: qsTr("Services") }] },
        { id: "system", label: qsTr("System"), pages: [{ id: "monitor", label: qsTr("Monitor") }, { id: "processes", label: qsTr("Processes") }, { id: "network", label: qsTr("Network") }, { id: "tunnel", label: "VPN" }, { id: "remote", label: qsTr("Remote") }, { id: "storage", label: qsTr("Storage") }, { id: "history", label: qsTr("History") }, { id: "updates", label: qsTr("Updates") }] },
        { id: "assistant", icon: "assistant", mark: Daemon.findings.length > 0, label: qsTr("Assistant"), pages: [{ id: "check", label: qsTr("Findings") }, { id: "selftest", label: qsTr("Self test") }, { id: "chat", label: qsTr("Conversation") }] },
        { id: "settings", icon: "settings", label: qsTr("Settings"), pages: [{ id: "settings", label: qsTr("Settings") }].concat(Desk.alone || Session.simulated ? [{ id: "colours", label: qsTr("Colours of the screen") }] : []) }
    ]
    // Installing goes on while the user is on other pages.
    readonly property string jobNote: jobText === "" || wayOut === "" ? jobText : jobText + " · " + (wayOut === "off" ? qsTr("then off") : qsTr("then a restart"))
    readonly property string jobText: {
        const job = Daemon.appStatus;
        if (job.phase === "cleaning")
            return qsTr("Making room …");
        if (job.phase === "upgrading")
            return qsTr("Updating the system") + (typeof job.progress === "number" ? " · " + Fmt.unit(job.progress, 0, "%") : " …");
        if (job.phase === "repairing")
            return qsTr("Repairing the packages …");
        if (job.phase !== "installing" && job.phase !== "removing")
            return "";
        const more = queue.length > 0 ? " · " + qsTr("%1 more").arg(queue.length) : "";
        const text = !job.app ? (job.phase === "installing" ? qsTr("Bringing back programs") : qsTr("Removing programs"))
                              : (job.phase === "installing" ? qsTr("Installing %1") : qsTr("Removing %1")).arg(Fmt.appName(job.app));
        return text + (typeof job.progress === "number" ? " · " + Fmt.unit(job.progress, 0, "%") : " …") + more;
    }
    // Whoever switches off in the middle of an installation leaves packages that
    // keep apt from doing anything else. So `off` or `restart` waits here.
    property string wayOut
    Binding { target: Session; property: "held"; value: window.installing }
    Connections {
        target: Session
        function onHeldBack(how: string): void {
            if (window.wayOut !== "") {
                confirm.ask(qsTr("Stay on after all?"), qsTr("The deck waits until everything is installed, and only then it leaves."), qsTr("Stay on"), () => window.wayOut = "", true);
                return;
            }
            confirm.ask(qsTr("Something is still being installed"),
                qsTr("Cut off in the middle, it would keep all other programs from being installed. The deck can wait for it and then go on by itself."),
                how === "off" ? qsTr("Switch off when it is done") : qsTr("Restart when it is done"), () => {
                    window.wayOut = how;
                    // It may have been done before the answer came.
                    if (!window.installing)
                        window.leaveNow();
                    else
                        toast.show(how === "off" ? qsTr("The deck switches off as soon as it is done") : qsTr("The deck restarts as soon as it is done"), false);
                }, true);
        }
    }
    function leaveNow(): void {
        const how = wayOut;
        wayOut = "";
        power(how);
    }
    Timer {
        id: leaveSoon
        interval: 1500
        onTriggered: if (window.wayOut !== "" && !window.installing) window.leaveNow()
    }

    // The setup has asked for it, the state of the switches comes first.
    property bool fitting: false
    Optimiser { id: fitter }
    Connections {
        target: Daemon
        function onTweaksChanged(): void {
            if (!window.fitting)
                return;
            window.fitting = false;
            fitter.begin();
        }
    }

    // A repair is offered wherever apt refuses to work because of it.
    property bool repairAsked: false
    function offerRepair(): void {
        if (repairAsked || installing)
            return;
        repairAsked = true;
        Daemon.previewRepair();
    }
    function askRepair(repair: var): void {
        const lines = [qsTr("An installation was cut off. Until it is finished, no program can be installed, removed or updated.")];
        if (repair.unfinished.length > 0)
            lines.push(qsTr("Unfinished: %1").arg(repair.unfinished.slice(0, 6).join(", ")));
        if (repair.remove.length > 0)
            lines.push(qsTr("Has to go for it: %1").arg(repair.remove.slice(0, 6).join(", ")));
        confirm.ask(qsTr("Repair the packages?"), lines.join("\n"), qsTr("Repair"), () => Daemon.repairPackages(), repair.remove.length === 0);
    }
    // True if this is a fault that a repair helps against.
    function repairable(fault: string): bool {
        if (!fault.includes("packages are left unfinished"))
            return false;
        offerRepair();
        return true;
    }

    // Programs that wait for their turn, apt does one thing at a time.
    property var queue: []
    onQueueChanged: if (!Session.simulated) Prefs.waitingApps = queue
    // What was left when the deck was switched off or Pi-Deck started again.
    Timer {
        interval: 4000
        running: Daemon.connected && Prefs.setupDone && Prefs.waitingApps.length > 0 && window.queue.length === 0 && !window.installing && !Session.simulated
        onTriggered: {
            const rest = Prefs.waitingApps.filter(id => id.includes(":") || Daemon.apps.some(a => a.id === id && !a.installed));
            if (rest.length > 0)
                window.enqueue(rest);
            else
                Prefs.waitingApps = [];
        }
    }
    readonly property bool installing: (Daemon.appStatus.phase ?? "idle") !== "idle"
    function enqueue(ids: var): void {
        queue = queue.concat(ids.filter(id => !queue.includes(id) && Daemon.appStatus.app !== id));
        nextInstall.restart();
    }
    Timer {
        id: nextInstall
        // The end of one is reported before the next may begin.
        interval: 400
        onTriggered: {
            if (window.queue.length === 0 || window.installing || !Daemon.connected || window.wayOut !== "")
                return;
            const id = window.queue[0];
            window.queue = window.queue.slice(1);
            Daemon.installApp(id);
        }
    }
    onInstallingChanged: {
        if (installing) {
            working = Daemon.appStatus.phase === "installing" ? Daemon.appStatus.app ?? "" : "";
            return;
        }
        if (wayOut !== "") {
            leaveSoon.restart();
            return;
        }
        nextInstall.restart();
        Wine.refresh();
        const done = Daemon.apps.find(a => a.id === working);
        if (done?.small_pages && !Daemon.appStatus.fault && !Session.simulated && Daemon.machine.page_size !== 4096)
            trySmallPages();
        working = "";
    }
    // The one that is installed right now.
    property string working
    // For programs that were made for Intel processors.
    function trySmallPages(): void {
        if (!Daemon.boot.small_pages_possible) {
            toast.show(qsTr("The kernel with 4K pages is not installed"), true);
            return;
        }
        confirm.ask(qsTr("Restart with the 4K kernel?"), qsTr("Programs for Intel processors need it. It counts for one start at first, then you decide whether it stays."),
            qsTr("Restart"), () => Daemon.tryBoot(Object.assign({}, Daemon.boot.saved, { "small-pages": true })), true);
    }
    readonly property var pages: ({
        start: "pages/StartPage.qml", clock: "pages/ClockPage.qml", fan: "pages/FanPage.qml", power: "pages/PowerPage.qml", tweaks: "pages/TweaksPage.qml", apps: "pages/AppsPage.qml", catalog: "pages/CatalogPage.qml", tidy: "pages/TidyPage.qml", windows: "pages/WindowsPage.qml", services: "pages/ServicesPage.qml",
        games: "pages/GamesPage.qml", layouts: "pages/LayoutsPage.qml", stream: "pages/StreamPage.qml", files: "pages/FilesPage.qml", projects: "pages/ProjectsPage.qml", transfer: "pages/TransferPage.qml", remote: "pages/RemotePage.qml", check: "pages/CheckPage.qml", selftest: "pages/SelfTestPage.qml", chat: "pages/ChatPage.qml",
        monitor: "pages/MonitorPage.qml", processes: "pages/ProcessPage.qml", network: "pages/NetworkPage.qml", tunnel: "pages/TunnelPage.qml", settings: "pages/SettingsPage.qml", storage: "pages/StoragePage.qml", history: "pages/HistoryPage.qml", colours: "pages/ColoursPage.qml", updates: "pages/UpdatePage.qml"
    })
    // Windows of other programs are only known without a desktop.
    function openWindow(program: string): var {
        return Desk.windows.find(w => w.program === program);
    }
    function settleRestored(before: string): void {
        const text = (before ? qsTr("What was there before is in %1.").arg(before.replace(Places.home, "~")) + " " : "") + qsTr("Pi-Deck starts again to use its old settings.");
        const old = Backup.oldApps;
        const missing = Daemon.apps.filter(a => !a.installed && (old.includes(a.id) || (a.id === "chrome" && old.includes("google-chrome-stable"))));
        if (missing.length === 0) {
            confirm.ask(qsTr("Everything is back"), text, qsTr("Start again"), () => Session.restartShell(), true);
            return;
        }
        menuBox.ask(qsTr("Everything is back"), text, [
            { id: "apps", icon: "download", label: qsTr("Fetch the programs from then as well"), detail: missing.map(a => a.name).join(", ") },
            { id: "plain", icon: "refresh", label: qsTr("Only start again") }
        ], id => {
            if (id === "apps")
                Prefs.waitingApps = missing.map(a => a.id);
            Session.restartShell();
        }, null);
    }
    // Starts a program or brings it back if it is open.
    function launch(id: string): void {
        Prefs.lastProgram = id;
        Prefs.used(id);
        if (!Desk.resume(id))
            Programs.start(id);
    }
    // The window a program shall share the screen with as soon as it is there.
    property int beside: 0
    function launchBeside(id: string): void {
        beside = Desk.windows.find(w => w.program !== id)?.id ?? 0;
        if (openWindow(id))
            putBeside(id);
        else
            launch(id);
    }
    // What else can be done with a program or a game.
    function programMenu(program: var): void {
        const game = !!(program.path || program.stream), pinned = Prefs.pinned.includes(program.id);
        const running = Desk.windows.find(w => w.program === program.id), other = Desk.windows.find(w => w.program !== program.id);
        const entries = [{ id: "pin", icon: "pin", label: pinned ? qsTr("Unpin") : qsTr("Pin to the start page") }];
        if (!game && other)
            entries.unshift({ id: "beside", icon: "split", label: qsTr("Open next to %1").arg(Programs.of(other.program, other.app).name ?? other.app) });
        if (running)
            entries.push({ id: "close", icon: "close", label: qsTr("Close") });
        entries.push(game ? { id: "library", icon: "game", label: program.stream ? qsTr("To streaming") : qsTr("To the library") } : { id: "remove", icon: "trash", label: qsTr("Uninstall …") });
        menuBox.ask(program.name, program.comment ?? "", entries, id => {
            switch (id) {
            case "pin": Prefs.pin(program.id, !pinned); break;
            case "beside": launchBeside(program.id); break;
            case "close": Desk.close(running.id); break;
            case "library": open(program.stream ? "stream" : "games"); break;
            case "remove":
                open("tidy");
                host.page.mark(program.id);
                break;
            }
        }, null);
    }
    function putBeside(program: string): void {
        const left = beside, right = openWindow(program)?.id ?? 0;
        beside = 0;
        if (left && right && Desk.windows.some(w => w.id === left))
            Desk.split(left, right, right);
    }
    // All groups of windows, over the one the user came from.
    function showSpaces(from: int): void {
        if (quickMenu.shown)
            quickMenu.leave();
        spacesBox.origin = from;
        spacesBox.open();
    }
    // By its number on the start page.
    function launchPinned(number: int): void {
        const id = Prefs.pinned[number - 1] ?? "";
        const moonlight = "game:moonlight:";
        if (quickMenu.shown)
            quickMenu.leave();
        if (id === "") {
            tell(qsTr("Nothing is pinned as number %1. Hold a program with the finger to pin it.").arg(number), false);
        } else if (id.startsWith(moonlight)) {
            const [host, app] = [id.slice(moonlight.length).split("/")[0], id.slice(id.indexOf("/", moonlight.length) + 1)];
            Streams.start(host, app);
        } else if (id.startsWith("game:")) {
            Games.start(id.slice(5));
        } else {
            launch(id);
        }
    }
    // The one in front goes to a side, the one before it takes the other.
    function arrangeFront(where: string): void {
        const front = Desk.windows[0]?.id ?? 0;
        const mate = Desk.pair.find(id => id !== front && Desk.pair.includes(front)) ?? Desk.windows.slice(1).find(w => w.space === Desk.space)?.id ?? Desk.windows[1]?.id ?? 0;
        if (!front)
            return;
        if (where === "fill") {
            Desk.fill(front);
        } else if (where === "small") {
            // The one that is small already goes on, whoever is in front.
            Desk.makeSmall(Desk.windows.find(w => w.small)?.id ?? front);
        } else if (mate) {
            const left = where === "left" ? front : mate, right = where === "left" ? mate : front;
            // Again for the one that is there already: more room, then less.
            const again = Desk.pair[0] === left && Desk.pair[1] === right;
            const more = where === "left" ? 60 : 40;
            Desk.split(left, right, front, !again ? 50 : Desk.share === 50 ? more : Desk.share === more ? 100 - more : 50);
        } else
            Session.notify("Pi-Deck", qsTr("Open a second program first"), false);
    }
    // Programs the user always wants, once when the session begins.
    property bool companionsDue: Session.firstStart
    property bool bringing: false
    function startCompanions(): void {
        if (!companionsDue || Programs.list.length === 0)
            return;
        companionsDue = false;
        if (Prefs.reopen) {
            let last = [];
            try {
                last = JSON.parse(Prefs.openBefore || "[]");
            } catch (e) {
                // Written down anew in a moment.
            }
            returning = last.filter(p => Programs.list.some(l => l.id === p.id) && !Prefs.companions.includes(p.id));
        }
        if (Prefs.companions.length > 0) {
            Desk.stayInFront(20);
            bringing = true;
            for (const id of Prefs.companions)
                Programs.start(id);
            bringing = false;
        }
        bringNext();
    }
    // What was open the last time, one after the other, because a window only
    // tells who it is and not who started it.
    property var returning: []
    function bringNext(): void {
        patience.stop();
        if (returning.length === 0)
            return;
        Desk.stayInFront(20);
        bringing = true;
        Programs.start(returning[0].id);
        bringing = false;
        patience.restart();
    }
    function programOf(w: var): string { return Programs.of(w.program, w.app).id ?? ""; }
    Timer {
        id: patience
        interval: 15000
        onTriggered: {
            window.returning = window.returning.slice(1);
            window.bringNext();
        }
    }
    // Written down a moment later. When the deck is switched off, the windows
    // go one by one, and that must not count.
    property bool goingDown: false
    Timer {
        id: noting
        interval: 4000
        onTriggered: {
            const seen = [];
            // The one that was used last comes last and lies on top again.
            for (const w of Desk.windows.slice().reverse()) {
                const id = window.programOf(w);
                if (Programs.list.some(p => p.id === id) && !seen.some(p => p.id === id))
                    seen.push({ id: id, space: w.space ?? 1 });
            }
            seen.sort((a, b) => a.space - b.space);
            const text = JSON.stringify(seen);
            if (text !== Prefs.openBefore)
                Prefs.openBefore = text;
        }
    }
    Connections {
        target: Desk
        function onWindowsChanged(): void {
            const next = window.returning[0];
            const back = next ? Desk.windows.find(w => window.programOf(w) === next.id) : undefined;
            if (back) {
                if (next.space > 1)
                    Desk.moveTo(back.id, next.space);
                window.returning = window.returning.slice(1);
                window.bringNext();
            }
            if (Prefs.reopen && !window.goingDown && !window.companionsDue && window.returning.length === 0)
                noting.restart();
        }
    }
    Connections {
        target: Session
        function onGoingDown(): void {
            window.goingDown = true;
            noting.stop();
        }
        function onFailed(): void { window.goingDown = false; }
    }
    // Also reaches somebody who is in another program right now.
    function tell(text: string, bad: bool): void {
        if (active || Session.simulated)
            toast.show(text, bad);
        else
            Session.notify("Pi-Deck", text, bad);
    }
    function power(id: string): void {
        switch (id) {
        case "off": Session.powerOff(); break;
        case "restart": Session.reboot(); break;
        case "logout":
            goingDown = true;
            noting.stop();
            Desk.logOut();
            break;
        case "lock": lock(); break;
        case "screen":
            Desk.goBack();
            Desk.screenOff();
            break;
        }
    }
    // Whoever has never done it should know first how to come back.
    function withKey(then: var): void {
        if (Prefs.lockKnown) {
            then();
            return;
        }
        confirm.ask(qsTr("How you come back"), qsTr("Unlocking takes the password of %1 and a keyboard, the one on the screen does not show up there.").arg(Session.user), qsTr("Understood"), () => {
            Prefs.lockKnown = true;
            then();
        }, true);
    }
    function lock(): void { withKey(() => Session.lock(Theme.accent)); }
    property string route: pages[Prefs.startPage] ? Prefs.startPage : "start"
    readonly property var area: areas.find(a => a.pages.some(p => p.id === route))

    function open(id: string): void {
        const target = areas.find(a => a.id === id)?.pages[0].id ?? id;
        if (target !== route)
            route = target;
    }
    // An area opens where the user has left it, a second touch leads to its
    // first page.
    property var lastPages: ({})
    // `area` may still be the old one here.
    onRouteChanged: {
        lastPages[areas.find(a => a.pages.some(p => p.id === route)).id] = route;
        // Its questions belong to the page that was left.
        if (exam.shown)
            exam.close();
    }
    function openArea(id: string): void { open(id === area.id ? id : lastPages[id] ?? id); }
    function step(by: int): void {
        const all = areas.reduce((ids, a) => ids.concat(a.pages.map(p => p.id)), []);
        open(all[(all.indexOf(route) + by + all.length) % all.length]);
    }
    // Where the user was on each page.
    property var remembered: ({})
    // Taking the focus asks the compositor to bring Pi-Deck to the front. When
    // a menu closes because another program is chosen, that must not happen,
    // and who is chosen is only known a moment later.
    function refocus(): void { Qt.callLater(refocusNow); }
    function refocusNow(): void {
        if (setup.active || Desk.leaving || dialog || quickMenu.shown)
            return;
        // Something on the page has taken it since, such as the search.
        if (active && !focusLost && Navigator.contains(host.page, activeFocusItem))
            return;
        const last = remembered[route];
        const entry = host.page?.entry;
        if (last && last.visible && last.enabled)
            last.forceActiveFocus();
        else if (host.page?.land)
            // Knows better than a property where to go, see the files.
            host.page.land();
        else if (entry && entry.visible && entry.enabled)
            entry.forceActiveFocus();
        else if (!Navigator.enter(host.page))
            stage.forceActiveFocus();
    }

    // The focused item can disappear, for example with the entry it belongs to.
    // Looked at a moment later, because every change passes through this state.
    readonly property bool focusLost: !activeFocusItem || !activeFocusItem.activeFocusOnTab || !activeFocusItem.visible || !activeFocusItem.enabled
    function settleFocus(): void {
        if (dialog || quickMenu.shown || setup.active)
            return;
        if (focusLost) {
            if (active && Navigator.keyboard)
                refocus();
        } else if (Navigator.contains(host.page, activeFocusItem)) {
            remembered[route] = activeFocusItem;
        }
    }
    onActiveFocusItemChanged: Qt.callLater(settleFocus)
    onFocusLostChanged: Qt.callLater(settleFocus)

    // The one in front that wants an answer.
    readonly property Item dialog: ring.shown ? ring : timeBox.shown ? timeBox : clipBox.shown ? clipBox : signsBox.shown ? signsBox : sketchBox.shown ? sketchBox : keysBox.shown ? keysBox : exam.shown ? exam : powerMenu.shown ? powerMenu : news.shown ? news : cover.shown ? cover : search.shown ? search : password.shown ? password : input.shown ? input : form.shown ? form : menuBox.shown ? menuBox : pictures.shown ? pictures : picker.shown ? picker : confirm.shown ? confirm : controllerBox.shown ? controllerBox : today.shown ? today : spacesBox.shown ? spacesBox : null

    // The small window of another program would lie on top.
    readonly property bool crowded: Desk.windows.some(w => w.small) && (dialog !== null && dialog !== cover || quickMenu.shown)
    onCrowdedChanged: Desk.makeRoom(crowded)

    // Shows a folder, and in it the file with this name.
    function openFolder(path: string, name: string): void {
        open("files");
        host.page.here.enter(path, name);
    }
    function openSearch(): void {
        if (dialog || setup.active)
            return;
        // Closing the menu would lead back to the program below.
        if (quickMenu.shown)
            quickMenu.leave();
        search.open();
    }
    readonly property var engines: ({
        duckduckgo: "https://duckduckgo.com/?q=", startpage: "https://www.startpage.com/do/search?q=", google: "https://www.google.com/search?q=", wikipedia: "https://" + Qt.locale().name.slice(0, 2) + ".wikipedia.org/w/index.php?search="
    })
    // What was chosen in the search.
    function take(kind: string, value: var): void {
        switch (kind) {
        case "window": Desk.activate(value); break;
        case "program": launch(value); break;
        case "game": Games.start(value); break;
        case "stream": Streams.start(value.host, value.app); break;
        case "project":
            open("projects");
            host.page.chosen = value;
            break;
        case "page": open(value); break;
        case "settings": openSettings(value); break;
        case "file": value.folder ? openFolder(value.path, "") : Programs.open(value.path); break;
        case "line": Programs.runLine(value); break;
        case "store":
            open("catalog");
            host.page.find(value);
            break;
        case "web": Programs.open((engines[Prefs.webSearch] ?? engines.duckduckgo) + encodeURIComponent(value)); break;
        case "profile": Daemon.change("profile", value); break;
        case "power": ["screen", "lock"].includes(value) ? power(value) : confirm.ask(value === "off" ? qsTr("Switch off?") : value === "restart" ? qsTr("Restart?") : qsTr("Log out?"), qsTr("Open programs are closed."), qsTr("Yes"), () => window.power(value), true); break;
        case "timer":
            Timers.start(value.seconds, value.label);
            tell(qsTr("The timer runs: %1").arg(Fmt.countdown(value.seconds)), false);
            break;
        case "alarm":
            Timers.alarm = { on: true, time: value, days: [] };
            tell(qsTr("The alarm rings at %1").arg(Fmt.soon(Timers.alarmAt)), false);
            break;
        case "result":
            Session.copy(value);
            tell(qsTr("%1 is in the clipboard").arg(value), false);
            break;
        case "do":
            switch (value) {
            case "picture": onTop.takePicture(false); break;
            case "cutout": onTop.takePicture(true); break;
            case "film": onTop.film(); break;
            case "mute": Audio.muted = !Audio.muted; break;
            case "wifi": Network.wifiOn = !Network.wifiOn; break;
            case "look": Prefs.look = Theme.bright ? "dark" : "bright"; break;
            case "tunnel": Tunnels.set(Tunnels.list[0].id, !Tunnels.list[0].on); break;
            case "bluetooth": Bluetooth.on = !Bluetooth.on; break;
            case "night": Prefs.nightLight = Prefs.nightLight === "off" ? "evening" : "off"; break;
            case "values": Prefs.overlay = !Prefs.overlay; break;
            case "bar": Prefs.bar = !Prefs.bar; break;
            case "terminal": Programs.openTerminal(Places.home); break;
            case "today": today.open(); break;
            case "clips": clipBox.open(0); break;
            case "signs": signsBox.open(0, null); break;
            case "spaces": showSpaces(0); break;
            case "keys": keysBox.open(); break;
            case "later": switchOffLater(); break;
            }
        }
    }

    function openSettings(group: string): void {
        open("settings");
        host.page.group = group;
    }

    // Once for everybody who still runs Pi-Deck on top of a desktop.
    function offerSession(): void {
        if (Prefs.sessionOffered || Desk.alone || setup.active || dialog || !Prefs.setupDone)
            return;
        const state = Daemon.host;
        if (!state.session || state.session === "pideck" || !state.sessions.some(s => s.id === "pideck"))
            return;
        Prefs.sessionOffered = true;
        confirm.ask(qsTr("New: Pi-Deck without the desktop"),
            qsTr("Pi-Deck can now be the whole interface. The deck starts straight into it and programs open without the desktop showing up. The desktop stays installed."),
            qsTr("Set it up"), () => {
                window.openSettings("deck");
            }, true);
    }

    // For the test that looks at every page.
    readonly property var setupShots: ["hello", "region", "wifi", "look", "start", "programs", "deck", "done"]
    // Boxes on top of the start page.
    readonly property var boxShots: ({
        "box-today": () => {
            Timers.start(754, qsTr("Pizza"));
            today.open();
        },
        "box-alarm": () => timeBox.open(true),
        "box-timer": () => timeBox.open(false),
        "box-ring": () => ring.show({ kind: "timer", label: qsTr("Pizza") }),
        "box-day": () => { Prefs.startCardKind = "today"; },
        "box-rest": () => { Prefs.restStyle = "digital"; },
        "box-rest-flip": () => { Prefs.restStyle = "flip"; },
        "box-rest-analog": () => { Prefs.restStyle = "analog"; },
        "box-rest-words": () => { Prefs.restStyle = "words"; },
        "box-rest-values": () => { Prefs.restStyle = "values"; },
        "box-keys": () => keysBox.open(),
        "box-spaces": () => spacesBox.open(),
        "box-news": () => news.open("1.1.0"),
        "box-sketch": () => sketchBox.open(":/images/city.jpg", 0),
        "box-signs": () => {
            Prefs.signs = ["❤️", "👍", "😂", "🎉", "→", "°"];
            signsBox.open(0, null);
            signsBox.choose("smileys");
        },
        "box-power": () => powerMenu.open(),
        "box-try": () => controllerBox.open("", qsTr("Try it out")),
        "box-buttons": () => {
            ControllerMaps.set("games", ControllerMaps.presets.shooter);
            controllerBox.open("games", qsTr("Buttons in games"));
            controllerBox.select("south");
        }
    })
    function screenshotPages(): var {
        const groups = ["start", "display", "rest", "sound", "bluetooth", "input", "controller", "games", "programs", "edge", "tiles", "backup", "deck"].map(g => "settings-" + g);
        return Object.keys(pages).concat(groups, ["store-games", "store-search", "store-sheet", "quickmenu"], Object.keys(boxShots), setupShots.map(s => "setup-" + s));
    }
    function showForScreenshot(name: string): void {
        if (name === "quickmenu")
            quickMenu.open();
        else
            quickMenu.close();
        if (dialog)
            dialog.close();
        restClock.shown = name.startsWith("box-rest");
        if (boxShots[name]) {
            open("start");
            boxShots[name]();
        }
        setup.active = name.startsWith("setup-");
        if (setup.active)
            setup.item.show(name.slice(6));
        if (name.startsWith("settings-"))
            openSettings(name.slice(9));
        else if (pages[name])
            open(name);
        if (name.startsWith("store-")) {
            open("catalog");
            host.page.showForScreenshot(name.slice(6));
        }
    }

    // Only the program in front may fill the clipboard.
    property string phoneText
    function copyPhoneText(): void {
        if (phoneText === "")
            return;
        Session.copy(phoneText);
        phoneText = "";
        toast.show(qsTr("Text from the phone is in the clipboard"), false);
    }

    // Something was wrong while another program was in front.
    property bool missedAlert: false
    // Nothing to do while another program is in front.
    onActiveChanged: {
        if (active) {
            missedAlert = false;
            Qt.callLater(settleFocus);
            copyPhoneText();
        }
    }

    Binding {
        target: Daemon
        property: "paused"
        value: !window.active && window.visibility !== Window.Windowed && !Prefs.overlay && !Prefs.bar
    }
    OnTop {
        id: onTop
        onSaid: (text, bad) => toast.show(text, bad)
        onTaken: path => sketchBox.open(path, Desk.takeOrigin())
    }
    Connections {
        target: Session
        // From the message about a picture of the screen.
        function onChosen(action: string, picture: string): void {
            if (window.dialog || setup.active)
                return;
            if (quickMenu.shown)
                quickMenu.leave();
            if (action === "phone") {
                Exchange.offer([picture]);
                window.open("transfer");
            } else {
                sketchBox.open(picture, window.pictured);
            }
            Desk.stay();
        }
    }
    // The program that was in front when the last picture was taken.
    property int pictured: 0
    Connections {
        target: Desk
        function onPictureTaken(): void { window.pictured = window.active ? 0 : Desk.windows[0]?.id ?? 0; }
    }
    Binding {
        target: Theme
        property: "accentName"
        value: Prefs.accent
    }
    Binding {
        target: Theme
        property: "bright"
        value: Prefs.look === "bright" || Prefs.look === "day" && window.byDay
    }
    // Looked at once a minute is often enough.
    property bool byDay: true
    Timer {
        interval: 60000
        repeat: true
        running: Prefs.look === "day"
        triggeredOnStart: true
        onTriggered: {
            const hour = new Date().getHours();
            window.byDay = hour >= 7 && hour < 19;
        }
    }
    Binding {
        target: Theme
        property: "motion"
        value: Prefs.motion
    }
    Binding {
        target: Navigator
        property: "scope"
        value: stage.scope
    }
    Binding {
        target: Navigator
        property: "smooth"
        value: Prefs.motion
    }
    Binding {
        target: Idle
        property: "after"
        value: Prefs.dimAfter * 60
    }
    Binding {
        target: Idle
        property: "hidePointer"
        value: Prefs.hidePointer
    }
    Connections {
        target: Idle
        // The clock has to be seen from the other end of the room.
        function onAsleepChanged(): void { Backlight.rest(Idle.asleep && !Prefs.restClock); }
    }
    Binding {
        target: Daemon
        property: "bootWatched"
        value: window.route === "clock"
    }
    Binding {
        target: Daemon
        property: "historyPoints"
        value: host.page?.historyPoints ?? 0
    }
    Binding {
        target: Theme
        property: "scale"
        value: Math.max(0.5, Math.min(window.width / 1024, window.height / 600))
    }

    // Everything is laid out for 1024 × 600 and enlarged on bigger screens.
    FocusScope {
        id: stage
        width: window.width / Theme.scale
        height: window.height / Theme.scale
        scale: Theme.scale
        transformOrigin: Item.TopLeft
        focus: true

        // What the graphics hardware cannot do. Nothing of this runs without a
        // choice of the user.
        layer.enabled: Tint.painting && GraphicsInfo.api !== GraphicsInfo.Software
        layer.textureSize: Qt.size(window.width, window.height)
        layer.effect: TintEffect {}
        Rectangle { anchors.fill: parent; z: -1; visible: stage.layer.enabled; color: Theme.ground }

        readonly property Item scope: window.dialog ?? (quickMenu.shown ? quickMenu : setup.active ? setup.item : stage)

        Keys.onPressed: event => {
            switch (event.key) {
            case Qt.Key_Left:
            case Qt.Key_Right:
            case Qt.Key_Up:
            case Qt.Key_Down:
                Navigator.move(scope, event.key);
                break;
            case Qt.Key_Escape:
            case Qt.Key_Back:
                if (event.isAutoRepeat)
                    break;
                if (window.dialog)
                    window.dialog.close();
                else if (quickMenu.shown)
                    quickMenu.close();
                else if (!setup.active && !host.page?.stepBack?.())
                    window.open(host.page?.above ?? "start");
                break;
            case Qt.Key_M:
            case Qt.Key_Menu:
                if (setup.active || window.dialog || event.isAutoRepeat)
                    break;
                if (quickMenu.shown)
                    quickMenu.close();
                else
                    quickMenu.open();
                break;
            case Qt.Key_Slash:
            case Qt.Key_Search:
            case Qt.Key_F3:
                if (!window.dialog && !quickMenu.shown && !setup.active && host.page?.startSearch)
                    host.page.startSearch();
                else
                    window.openSearch();
                break;
            case Qt.Key_K:
            case Qt.Key_F:
                if (!(event.modifiers & Qt.ControlModifier))
                    return;
                window.openSearch();
                break;
            case Qt.Key_F11:
                window.visibility = window.visibility === Window.FullScreen ? Window.Windowed : Window.FullScreen;
                break;
            default:
                return;
            }
            event.accepted = true;
        }

        PageHost {
            id: host
            objectName: "host"
            // Notices at the bottom make the page shorter, nothing hides below.
            readonly property real covered: footer.y - Math.min(trial.wanted ? trial.y : footer.y, proposal.wanted ? proposal.y : footer.y, lost.visible ? lost.y : footer.y)
            clip: covered > 0
            anchors { left: parent.left; right: parent.right; top: parent.top; bottom: footer.top; bottomMargin: covered }
            headerHeight: header.height
            sources: window.pages
            order: window.areas.reduce((ids, a) => ids.concat(a.pages.map(p => p.id)), [])
            route: window.route
            onArrived: Qt.callLater(window.refocus)
        }
        Connections {
            target: host.page
            ignoreUnknownSignals: true
            // Lists may take a moment until there is something to choose.
            function onEntryChanged(): void { Qt.callLater(window.settleFocus); }
            function onOpenRequested(id: string): void { window.open(id); }
            function onTodayRequested(): void { today.open(); }
            function onSetupRequested(): void { setup.active = true; }
            function onKeysRequested(): void { keysBox.open(); }
            function onPlaceRequested(): void { window.choosePlace(); }
            function onControllerRequested(subject: string, title: string): void { controllerBox.open(subject, title); }
            function onConfirmRequested(title: string, text: string, action: string, callback: var): void {
                confirm.ask(title, text, action, callback);
            }
            function onOfferRequested(title: string, text: string, action: string, callback: var): void {
                confirm.ask(title, text, action, callback, true);
            }
            function onTrialRequested(title: string, text: string, action: string, callback: var, refused: var): void {
                confirm.insist(title, text, action, callback, false, refused, 15);
            }
            function onExamRequested(kind: string, question: var, callback: var): void { exam.ask(kind, question, callback); }
            function onPadRequested(shown: bool): void { window.padShown = shown; }
            function onLockRequested(callback: var): void { window.withKey(callback); }
            function onNoticeRequested(text: string): void { toast.show(text, true); }
            function onNewsRequested(): void { news.open(""); }
            function onToldRequested(text: string): void { toast.show(text, false); }
            function onInputRequested(question: var, callback: var): void { input.ask(question, callback); }
            function onFormRequested(question: var, callback: var): void { form.ask(question, callback); }
            function onMenuRequested(title: string, text: string, entries: var, callback: var, refused: var): void {
                menuBox.ask(title, text, entries, callback, refused);
            }
            function onPickRequested(title: string, entries: var, current: string, callback: var): void {
                picker.ask(title, entries, current, callback);
            }
            function onPictureRequested(callback: var): void { pictures.ask(callback); }
            function onLaunchRequested(id: string): void { window.launch(id); }
            function onMoreRequested(program: var): void { window.programMenu(program); }
            function onInstallRequested(id: string): void { window.enqueue([id]); }
            function onKernelRequested(): void { window.trySmallPages(); }
            function onToolsRequested(): void {
                window.open("catalog");
                host.page.group = "code";
            }
            function onCatalogRequested(group: string): void {
                window.open("catalog");
                host.page.group = group;
            }
            function onEditRequested(path: string): void { sketchBox.open(path, 0, true); }
            function onFolderRequested(path: string, name: string): void { window.openFolder(path, name); }
        }
        HeaderBar {
            id: header
            width: parent.width
            tabs: window.areas
            current: window.area.id
            picture: window.route === "start" ? host.page?.ink ?? null : null
            onOpened: id => window.openArea(id)
            onUpdateRequested: window.open("updates")
            onMenuRequested: quickMenu.open()
            onSearchRequested: window.openSearch()
            onTodayRequested: today.open()
        }
        // The names of the pages are longer in some languages than in others.
        function tellRoom(): void {
            if (host.page?.taken !== undefined)
                host.page.taken = pivot.x + pivot.width;
        }
        function tellQueue(): void {
            if (host.page?.queue !== undefined)
                host.page.queue = window.queue;
        }
        Connections {
            target: host
            function onPageChanged(): void {
                stage.tellRoom();
                stage.tellQueue();
            }
        }
        Connections { target: window; function onQueueChanged(): void { stage.tellQueue(); } }
        Pivot {
            id: pivot
            objectName: "pivot"
            x: Theme.margin
            onWidthChanged: stage.tellRoom()
            y: header.height + 10
            // Keeps its entries while it fades out.
            // The files and the settings need the room, their pages lead to each other.
            readonly property bool needed: window.area.pages.length > 1 && !["files", "settings"].includes(window.area.id)
            property var last: []
            onNeededChanged: if (needed) last = window.area.pages
            opacity: needed ? 1 : 0
            visible: opacity > 0
            enabled: needed
            Behavior on opacity { NumberAnimation { duration: Theme.normal } }
            pages: needed ? window.area.pages : last
            current: window.route
            onOpened: id => window.open(id)
        }
        FooterBar {
            id: footer
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            hints: host.page?.hints ?? []
            note: window.jobNote || (host.page?.note ?? "")
            onMenuRequested: quickMenu.open()
        }

        TrialBanner {
            id: trial
            anchors { left: parent.left; right: parent.right; bottom: footer.top }
            shown: window.route !== "clock" && !setup.active && Daemon.connected
            onOpenRequested: window.open("clock")
        }

        ProposalBanner {
            id: proposal
            anchors { left: parent.left; right: parent.right; bottom: trial.wanted ? trial.top : footer.top }
            shown: !setup.active && Daemon.connected
        }

        // The service is gone. Old readings must not look like current ones.
        Rectangle {
            id: lost
            visible: Daemon.asked && !Daemon.connected && !setup.active
            anchors { left: parent.left; right: parent.right; bottom: footer.top }
            height: 64
            color: Theme.raised
            Rectangle { width: parent.width; height: 2; color: Theme.error }
            DeckText {
                anchors { left: parent.left; leftMargin: Theme.margin; right: again.left; rightMargin: 16; verticalCenter: parent.verticalCenter }
                text: qsTr("The system service does not answer. The kernel takes care of the fan.")
                color: Theme.errorText
                font.weight: Font.DemiBold
            }
            DeckButton {
                id: again
                anchors { right: parent.right; rightMargin: Theme.margin; verticalCenter: parent.verticalCenter }
                text: qsTr("Try again")
                onClicked: Daemon.retry()
            }
        }

        Loader {
            id: setup
            objectName: "setup"
            anchors.fill: parent
            active: !Prefs.setupDone
            source: "Setup.qml"
            Connections {
                target: setup.item
                function onInputRequested(question: var, callback: var): void { input.ask(question, callback); }
                function onPickRequested(title: string, entries: var, current: string, callback: var): void { picker.ask(title, entries, current, callback); }
                function onFinished(): void {
                    // Gone as soon as the setup counts as done.
                    const restore = setup.item.restore;
                    if (setup.item.fit) {
                        window.fitting = true;
                        Daemon.loadTweaks();
                    }
                    window.enqueue(setup.item.chosen);
                    Prefs.setupDone = true;
                    Prefs.seenVersion = Session.version;
                    if (restore)
                        window.openSettings("backup");
                    setup.active = false;
                    window.refocus();
                    if (!Session.simulated)
                        window.offerSession();
                }
            }
        }
        NewsBox {
            id: news
            objectName: "news"
            anchors.fill: parent
            onClosed: window.refocus()
        }
        // Two devices with one address notice each other a moment after the
        // connection, and then nobody finds the deck any more.
        Timer { id: addressCheck; interval: 60000; onTriggered: Daemon.checkHealth() }
        Connections {
            target: Network
            property string last
            function onChanged(): void {
                if (Network.address === last)
                    return;
                last = Network.address;
                if (last !== "" && !Session.simulated)
                    addressCheck.restart();
            }
        }
        Connections {
            target: Daemon
            property string told
            function onFindingsChanged(): void {
                const twice = Daemon.findings.find(f => f.kind === "address-conflict");
                if (twice && twice.id !== told)
                    window.tell(Fmt.finding(twice).title + ". " + qsTr("The findings say what helps."), true);
                told = twice?.id ?? "";
            }
        }
        // Once after every update.
        Timer {
            interval: 1500
            running: Prefs.setupDone && Prefs.seenVersion !== Session.version && !Session.simulated && window.active && window.dialog === null && !quickMenu.shown
            onTriggered: {
                // Also says what goes with the new version and is not there.
                Daemon.checkHealth();
                news.open(Prefs.seenVersion);
                Prefs.seenVersion = Session.version;
            }
        }
        QuickMenu {
            id: quickMenu
            objectName: "quickMenu"
            anchors.fill: parent
            onClosed: window.refocus()
            onPowerRequested: powerMenu.open()
            onSettingsRequested: group => window.openSettings(group)
            onLaunchRequested: id => window.launch(id)
            onPictureRequested: onTop.takePicture()
            onFilmRequested: onTop.film()
            onClipsRequested: window => clipBox.open(window)
            onActionRequested: id => id === "terminal" ? Programs.openTerminal(Places.home) : id === "later" ? window.switchOffLater() : window.power(id)
            onTodayRequested: window => {
                today.origin = window;
                today.open();
            }
            onHomeRequested: window.open("start")
            onSpacesRequested: from => window.showSpaces(from)
            onOpenRequested: id => window.open(id)
        }
        // Asks questions of its own, which have to lie on top.
        TodayBox {
            id: today
            objectName: "today"
            anchors.fill: parent
            onClosed: window.refocus()
            onPlaceWanted: window.choosePlace()
            onAlarmWanted: timeBox.open(true)
            onLengthWanted: timeBox.open(false)
        }
        ControllerBox {
            id: controllerBox
            objectName: "controllerBox"
            anchors.fill: parent
            onClosed: window.refocus()
            onPickRequested: (title, entries, current, callback) => picker.ask(title, entries, current, callback)
            onMenuRequested: (title, text, entries, callback) => menuBox.ask(title, text, entries, callback, null)
        }
        ConfirmBox {
            id: confirm
            objectName: "confirm"
            anchors.fill: parent
            onClosed: window.refocus()
        }
        MenuBox {
            id: menuBox
            objectName: "menuBox"
            anchors.fill: parent
            onClosed: window.refocus()
        }
        FormBox {
            id: form
            objectName: "form"
            anchors.fill: parent
            onClosed: window.refocus()
        }
        PickBox {
            id: picker
            objectName: "picker"
            anchors.fill: parent
            onClosed: window.refocus()
        }
        PictureBox {
            id: pictures
            objectName: "pictures"
            anchors.fill: parent
            onClosed: window.refocus()
        }
        InputBox {
            id: input
            objectName: "input"
            anchors.fill: parent
            onClosed: window.refocus()
        }
        // Without a desktop nobody else asks for the password.
        InputBox {
            id: password
            objectName: "password"
            anchors.fill: parent
            onClosed: window.refocus()
        }
        SearchBox {
            id: search
            objectName: "search"
            anchors.fill: parent
            pages: window.areas.reduce((all, a) => all.concat(a.pages.map(p => ({ id: p.id, label: p.label, area: a.label === p.label ? qsTr("Page") : a.label }))), [])
            onClosed: window.refocus()
            onDismissed: Desk.goBack()
            onChosen: (kind, value) => window.take(kind, value)
        }
        ClipBox {
            id: clipBox
            objectName: "clipBox"
            anchors.fill: parent
            onClosed: window.refocus()
            onCopied: toast.show(qsTr("Ready to be pasted"), false)
        }
        SketchBox {
            id: sketchBox
            objectName: "sketchBox"
            anchors.fill: parent
            onClosed: window.refocus()
            onTold: (text, bad) => window.tell(text, bad)
            onSent: path => {
                Exchange.offer([path]);
                window.open("transfer");
            }
        }
        SignsBox {
            id: signsBox
            objectName: "signsBox"
            anchors.fill: parent
            onClosed: window.refocus()
            onCopied: toast.show(qsTr("Ready to be pasted"), false)
        }
        SpacesBox {
            id: spacesBox
            objectName: "spacesBox"
            anchors.fill: parent
            onClosed: window.refocus()
            onHomeRequested: window.open("start")
        }
        KeysBox {
            id: keysBox
            objectName: "keysBox"
            anchors.fill: parent
            onClosed: window.refocus()
        }
        LaunchCover {
            id: cover
            objectName: "cover"
            anchors.fill: parent
            onClosed: window.refocus()
            onOverdue: name => toast.show(qsTr("%1 has not opened a window").arg(name), true)
        }
        TimeBox {
            id: timeBox
            objectName: "timeBox"
            anchors.fill: parent
            onClosed: window.refocus()
        }
        RingBox {
            id: ring
            objectName: "ring"
            anchors.fill: parent
            onClosed: {
                window.refocus();
                Desk.goBack();
            }
        }
        PowerMenu {
            id: powerMenu
            objectName: "powerMenu"
            anchors.fill: parent
            onClosed: window.refocus()
            onDismissed: Desk.goBack()
            onChosen: id => id === "later" ? window.switchOffLater() : window.power(id)
        }
        ExamBox {
            id: exam
            objectName: "exam"
            anchors.fill: parent
            onClosed: window.refocus()
        }
        // Pulling at the right edge brings the quick menu in with the finger.
        Item {
            x: quickMenu.leftSide ? 0 : parent.width - width
            anchors { top: parent.top; bottom: parent.bottom }
            width: Prefs.edgeWidth
            enabled: Prefs.edgeSwipe && !quickMenu.shown && !setup.active && !window.dialog
            DragHandler {
                target: null
                xAxis.enabled: true
                yAxis.enabled: false
                onActiveChanged: active ? quickMenu.grab() : quickMenu.release(centroid.velocity.x * quickMenu.inwards)
                onActiveTranslationChanged: if (active) quickMenu.pull(activeTranslation.x * quickMenu.inwards)
            }
        }
        // Shows where the handle would be while it is being set up.
        Rectangle {
            visible: host.page?.showsEdge ?? false
            width: Prefs.edgeWidth
            height: Math.min(parent.height, Prefs.edgeLength)
            x: quickMenu.leftSide ? 0 : parent.width - width
            y: Prefs.edgePlace === "top" ? 0 : Prefs.edgePlace === "bottom" ? parent.height - height : (parent.height - height) / 2
            color: Theme.accent
            opacity: 0.55
            Behavior on width { NumberAnimation { duration: Theme.normal } }
            Behavior on height { NumberAnimation { duration: Theme.normal } }
            Behavior on y { NumberAnimation { duration: Theme.normal } }
        }
        FocusFrame {
            id: frame
            target: window.activeFocusItem
            scene: window.route + stage.scope
        }
        // How smooth it really is, for everybody who wants to know.
        Rectangle {
            visible: Prefs.frameRate
            anchors { left: parent.left; leftMargin: 8; bottom: footer.top; bottomMargin: 8 }
            width: rate.implicitWidth + 20
            height: 28
            radius: 6
            color: Theme.ground
            border.color: Theme.line
            z: 50
            FrameMeter { id: meter; window: Prefs.frameRate ? window : null }
            DeckText {
                id: rate
                anchors.centerIn: parent
                text: meter.rate > 0 ? qsTr("%1 fps, longest %2 ms").arg(meter.rate).arg(meter.longest) : qsTr("At rest")
                font.family: Theme.display
                font.pixelSize: 13
            }
        }
        Toast {
            id: toast
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 8 }
        }
        // Monitors that cannot be dimmed get at least a dark picture.
        Rectangle {
            anchors.fill: parent
            z: 100
            color: "black"
            opacity: Idle.asleep ? (Prefs.restClock ? 1 : 0.9) : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: Idle.asleep ? 5 * Theme.slow : Theme.normal } }
        }
        RestClock { id: restClock; anchors.fill: parent; z: 101; shown: Idle.asleep && Prefs.restClock }
    }

    Connections {
        target: Navigator
        function onTabPressed(back: bool): void {
            if (!setup.active && !quickMenu.shown && !window.dialog)
                host.page?.tab ? host.page.tab(back) : window.step(back ? -1 : 1);
            else if (signsBox.shown)
                signsBox.turn(back ? -1 : 1);
            else
                Navigator.move(stage.scope, back ? Qt.Key_Up : Qt.Key_Down);
        }
    }
    Connections {
        target: Daemon
        function onHostChanged(): void { if (!Session.simulated) window.offerSession(); }
        function onDone(action: string, entry: real): void {
            if (action === "remedy")
                toast.show(qsTr("Done"), false);
            else if (action === "undo" && entry > 0)
                toast.show(qsTr("Taken back"), false);
            else if (action === "keep")
                toast.show(qsTr("Kept for every start from now on"), false);
            else if (action === "check")
                toast.show(Daemon.update.offered ? qsTr("Version %1 is available").arg(Daemon.update.offered.version) : qsTr("Pi-Deck is up to date"), false);
            else if (action === "change" && entry > 0)
                toast.show(qsTr("Applied"), false);
        }
        function onFailed(action: string, kind: string, message: string): void {
            if (action === "repair")
                window.repairAsked = false;
            if (kind === "Disorder")
                window.offerRepair();
            else
                toast.show(Fmt.failure(kind, message), true);
        }
        function onRepairPreviewed(repair: var): void {
            window.repairAsked = false;
            window.askRepair(repair);
        }
        function onRepaired(fault: string): void {
            window.tell(fault ? qsTr("The repair did not work: %1").arg(fault) : qsTr("The packages are in order again"), fault !== "");
            Programs.refresh();
        }
        function onAlerted(kind: string, temperature: var): void {
            const text = Fmt.alert(kind, temperature);
            window.missedAlert = !window.active;
            if (window.active || Session.simulated)
                toast.show(text, true);
            else if (Prefs.warnOutside)
                Session.notify("Pi-Deck", text);
        }
        function onProposed(proposal: var): void {
            if (!window.active && !Session.simulated)
                Session.notify(qsTr("The assistant has a suggestion"), Fmt.request(proposal.request));
        }
        function onCleaned(fault: string): void { if (!window.repairable(fault)) toast.show(fault || qsTr("There is more room now"), fault !== ""); }
        function onUpgradeFinished(fault: string): void {
            if (!window.repairable(fault))
                toast.show(fault || qsTr("The system is up to date"), fault !== "");
            Programs.refresh();
        }
        function onProgramsMoved(installed: bool, fault: string): void {
            if (!window.repairable(fault))
                toast.show(fault || (installed ? qsTr("The programs are back") : qsTr("The programs are gone")), fault !== "");
            Programs.refresh();
        }
        function onAppFinished(id: string, installed: bool, fault: string): void {
            const name = Fmt.appName(id);
            if (!window.repairable(fault))
                toast.show(fault ? name + ": " + fault : installed ? qsTr("%1 is installed").arg(name) : qsTr("%1 is removed").arg(name), fault !== "");
            Programs.refresh();
            Chat.refresh();
        }
    }
    Connections {
        target: Desk
        function onAppeared(program: string): void {
            cover.close();
            if (window.beside > 0)
                Qt.callLater(window.putBeside, program);
        }
        function onAsleepChanged(asleep: bool): void {
            if (asleep && Prefs.lockAsleep && Session.canLock())
                Session.lock(Theme.accent);
        }
        function onKeyPressed(name: string): void {
            if (spacesBox.shown) {
                // The same key leads back.
                if (name === "spaces")
                    spacesBox.close();
                return;
            }
            if (signsBox.shown && name === "signs") {
                signsBox.close();
                return;
            }
            if (window.dialog || setup.active) {
                // From another program at least to what waits for an answer.
                if (name === "menu" && !window.active)
                    Desk.openMenu();
                return;
            }
            if (name.startsWith("app-")) {
                window.launchPinned(Number(name.slice(4)));
                return;
            }
            switch (name) {
            case "search": window.openSearch(); break;
            case "space-next": Desk.step(1); break;
            case "space-before": Desk.step(-1); break;
            case "space-take-next": Desk.step(1, true); break;
            case "space-take-before": Desk.step(-1, true); break;
            case "spaces":
                window.showSpaces(quickMenu.shown ? quickMenu.origin : Desk.takeOrigin());
                break;
            case "menu":
                if (quickMenu.shown)
                    quickMenu.close();
                else if (window.active && !Desk.leaving)
                    quickMenu.open();
                else
                    Desk.openMenu();
                break;
            case "clipboard": case "help": case "signs": {
                const field = activeFocusItem;
                const from = quickMenu.shown ? quickMenu.origin : Desk.takeOrigin();
                if (quickMenu.shown)
                    quickMenu.leave();
                if (name === "clipboard") {
                    clipBox.open(from);
                } else if (name === "signs") {
                    if (!signsBox.shown)
                        signsBox.open(from, from === 0 && field instanceof TextInput ? field : null);
                } else {
                    keysBox.origin = from;
                    keysBox.open();
                }
                break;
            }
            case "today":
                today.origin = quickMenu.shown ? quickMenu.origin : Desk.takeOrigin();
                if (quickMenu.shown)
                    quickMenu.leave();
                today.open();
                break;
            case "settings":
                if (quickMenu.shown)
                    quickMenu.leave();
                Desk.stay();
                window.open("settings");
                break;
            case "lock":
                // Pressed over another program it must not wait for an answer
                // nobody sees.
                if (Session.canLock() && (Prefs.lockKnown || window.active))
                    window.lock();
                else if (Session.canLock())
                    window.tell(qsTr("Lock once from the power menu first"), false);
                break;
            case "left": case "right": case "fill": case "small":
                // Only from inside of a program.
                if (quickMenu.shown || window.active)
                    break;
                window.arrangeFront(name);
                break;
            case "files": case "code":
                if (quickMenu.shown)
                    quickMenu.leave();
                window.openArea(name);
                break;
            }
        }
        function onPowerPressed(): void {
            Idle.wake();
            if (Prefs.powerButton === "ask" && !powerMenu.shown)
                powerMenu.open();
            else
                window.power(Prefs.powerButton === "screen" ? "screen" : "off");
        }
        // From Pi-Deck back to the last program, otherwise to the menu.
        function onHomePressed(): void {
            if (window.dialog || setup.active)
                return;
            if (quickMenu.shown)
                quickMenu.close();
            else if (Desk.windows.length > 0)
                Desk.activate(Desk.windows[0].id);
            else
                quickMenu.open();
        }
        function onArrangeFailed(): void { toast.show(qsTr("The screen does not allow that"), true); }
        function onHandleTouched(): void {
            if (window.dialog || setup.active)
                return;
            quickMenu.origin = Desk.windows[0]?.id ?? 0;
            quickMenu.open();
        }
        function onQuestionChanged(): void {
            const question = Desk.question;
            if (question.id === undefined) {
                password.finish();
                return;
            }
            password.ask({
                title: qsTr("Password needed"), text: question.message, action: qsTr("Allow"), secret: true,
                placeholder: qsTr("Password of %1").arg(question.user),
                problem: question.again ? qsTr("That was not the right one.") : "", refused: () => Desk.refuse()
            }, answer => Desk.answer(answer));
        }
    }
    Binding {
        target: Desk
        property: "grip"
        value: ({ shown: Prefs.edgeHandle, side: Prefs.edgeSide, place: Prefs.edgePlace, width: Prefs.edgeWidth, height: Prefs.edgeLength, way: Prefs.edgeWay })
    }
    Binding {
        target: Desk
        property: "alarm"
        // Heat, low voltage or a suggestion of the assistant that waits.
        value: window.missedAlert || proposal.waiting.length > 0
    }
    // A page that was empty gets something to choose.
    Connections {
        target: Daemon
        function onJournalChanged(): void { Qt.callLater(window.settleFocus); }
    }
    Connections {
        target: Programs
        function onOpened(path: string): void {
            if (Prefs.recentFiles && path.startsWith("/"))
                Prefs.openedFiles = [Math.floor(Date.now() / 1000) + " " + path].concat(Prefs.openedFiles.filter(f => f.slice(f.indexOf(" ") + 1) !== path)).slice(0, 20);
        }
        function onListChanged(): void {
            Qt.callLater(window.settleFocus);
            window.startCompanions();
        }
        function onWindowsProgram(path: string): void {
            confirm.ask(qsTr("This is a program for Windows"), qsTr("With Wine from the catalogue, many of them run on the deck. It needs about 5 GB with everything that belongs to it."), qsTr("Show it"), () => {
                window.open("catalog");
                host.page.group = "tools";
            }, true);
        }
        function onUnknown(path: string): void { toast.show(qsTr("There is no program for %1").arg(path.split("/").pop()), true); }
        function onStarted(id: string, name: string): void {
            if (window.bringing)
                return;
            if (Desk.alone) {
                Desk.expect(id);
                cover.show(Programs.of(id, ""));
            } else {
                toast.show(qsTr("%1 is starting …").arg(name), false);
            }
        }
        function onFailed(name: string): void { toast.show(qsTr("%1 could not be started").arg(name), true); }
    }
    Connections {
        target: Chat
        function onFailed(message: string): void { toast.show(message, true); }
    }
    Connections {
        target: Network
        function onJoined(name: string): void { toast.show(qsTr("Connected with %1").arg(name), false); }
        function onJoinFailed(name: string, reason: string): void {
            if (reason !== "password")
                toast.show(reason === "unreachable" ? qsTr("%1 cannot be reached").arg(name) : reason, true);
        }
    }
    Connections {
        target: Wine
        function onPreparing(): void { window.tell(qsTr("Wine prepares its folder, that takes about a minute. It may ask for a package, install it."), false); }
        function onBegun(name: string): void { if (name) toast.show(qsTr("%1 is starting …").arg(name), false); }
        function onFailed(reason: string): void { window.tell(reason === "prepare" ? qsTr("Wine could not prepare its folder") : qsTr("Wine could not be started"), true); }
    }
    Connections {
        target: Mixer
        function onMoved(name: string): void {
            Audio.refresh();
            toast.show(qsTr("The sound comes from %1 now").arg(name), false);
        }
        function onAbsent(name: string): void { window.tell(qsTr("%1 is connected, but plays nothing. The self test shows whether a package is missing.").arg(name), true); }
    }
    // A device wants to be sure that it talks to the right one.
    Connections {
        target: Bluetooth
        property bool asking: false
        function onQuestionChanged(): void {
            const question = Bluetooth.question;
            if (question.code === undefined) {
                if (asking && confirm.shown)
                    confirm.close();
                asking = false;
                return;
            }
            asking = true;
            const refused = () => { if (asking) { asking = false; Bluetooth.answer(false); } };
            if (question.confirm)
                confirm.insist(qsTr("Is it %1?").arg(question.code), qsTr("%1 should show the same number.").arg(question.name), qsTr("Yes, connect"), () => { asking = false; Bluetooth.answer(true); }, true, refused, 0);
            else
                confirm.insist(question.code, qsTr("Type this number on %1 and press Enter there.").arg(question.name), qsTr("Done"), () => { asking = false; }, true, refused, 0);
        }
        function onArrived(device: var): void {
            toast.show(device.battery >= 0 ? qsTr("%1 is connected, battery %2").arg(device.name).arg(Fmt.percent(device.battery)) : qsTr("Connected with %1").arg(device.name), false);
            if (["headphones", "sound"].includes(device.kind))
                Mixer.expect(device.name);
        }
        // In the middle of a game nobody knows why nothing moves any more.
        function onLeft(device: var): void { if (device.kind === "game") window.tell(qsTr("%1 is gone").arg(device.name), false); }
        function onWeak(device: var): void { window.tell(qsTr("%1 has %2 battery left").arg(device.name).arg(Fmt.percent(device.battery)), true); }
        function onFailed(name: string, reason: string): void {
            toast.show(reason === "refused" ? qsTr("%1 did not agree").arg(name) : qsTr("%1 cannot be reached").arg(name), true);
        }
    }
    Binding {
        target: Desk
        property: "restAfter"
        value: Prefs.offAfter * 60
    }
    Binding {
        target: Desk
        property: "input"
        value: ({ layout: Prefs.keyLayout, variant: Prefs.keyVariant, repeatRate: Prefs.keyRate, repeatDelay: Prefs.keyDelay, speed: Prefs.pointerSpeed,
            steady: Prefs.pointerSteady, natural: Prefs.scrollNatural, scroll: Prefs.scrollSpeed, leftHanded: Prefs.leftHanded })
    }
    Connections {
        target: Pictures
        function onFailed(): void { toast.show(qsTr("The picture could not be read"), true); }
    }
    // Next to the window, pages have no ground of their own that would hide it.
    LockPicture { x: window.width + 10; width: window.width; height: window.height }
    // ---------------------------------------------------------- time
    // Asks for a name first and then which of the places it is.
    function choosePlace(): void {
        const known = Weather.place.name ?? "";
        input.ask({ title: qsTr("Weather for which place?"), text: qsTr("The name and then the rough position go to open-meteo.com."), placeholder: qsTr("Town"), value: known, action: qsTr("Search") }, name => {
            Weather.find(name);
            toast.show(qsTr("Looking for %1 …").arg(name.trim()), false);
        });
    }
    function switchOffLater(): void {
        const minutes = [15, 30, 60, 90, 120];
        const running = Timers.offAt > 0;
        menuBox.ask(qsTr("Switch off later"), running ? qsTr("Right now it is %1.").arg(Qt.formatTime(new Date(Timers.offAt), "hh:mm")) : qsTr("A minute before, the deck says so."),
            (running ? [{ id: 0, icon: "close", label: qsTr("Stay on") }] : []).concat(minutes.map(m => ({ id: m, icon: "timer", label: m < 60 ? qsTr("In %1 minutes").arg(m) : m === 60 ? qsTr("In an hour") : qsTr("In %1 hours").arg((m / 60).toLocaleString(Qt.locale(), "f", m % 60 ? 1 : 0)) }))),
            m => {
                Timers.switchOffIn(m);
                Desk.goBack();
            }, () => Desk.goBack());
    }
    Connections {
        target: Weather
        function onFound(places: var, offline: bool): void {
            if (places.length === 0) {
                toast.show(offline ? qsTr("The weather service cannot be reached") : qsTr("No such place was found"), true);
                return;
            }
            menuBox.ask(qsTr("Which one?"), "", places.map((p, i) => ({ id: i, icon: "globe", label: p.name, detail: p.detail })).concat(Weather.place.name ? [{ id: -1, icon: "trash", label: qsTr("No weather any more") }] : []),
                i => Weather.choose(i < 0 ? {} : places[i]), null);
        }
    }
    Connections {
        target: Timers
        function onRingingChanged(): void {
            if (Timers.ringing.kind !== undefined) {
                Idle.wake();
                Desk.used();
                Desk.interrupt();
            }
        }
        function onOffSoon(): void { Session.notify(qsTr("The deck switches off in a minute"), qsTr("Tap the clock to stay on"), true); }
        function onOffNow(): void { window.power("off"); }
    }
    // --------------------------------------------------------- games
    property var played: ({})
    // Also after a crash or an update in the middle of a game.
    function restoreProfile(): void {
        if (Prefs.profileBefore === "" || !Daemon.connected || Games.running.path)
            return;
        Daemon.change("profile", Prefs.profileBefore);
        Prefs.profileBefore = "";
    }
    Connections { target: Daemon; function onConnectedChanged(): void { window.restoreProfile(); } }
    Connections {
        target: Games
        function onStarted(game: var, entry: string): void {
            window.played = game;
            Prefs.used("game:" + game.path);
            Prefs.lastProgram = "game:" + game.path;
            const wanted = game.profile ?? Prefs.gameProfile, now = Daemon.snapshot.profile;
            if (wanted !== "keep" && wanted !== now && Daemon.connected) {
                Prefs.profileBefore = Prefs.profileBefore || now;
                Daemon.change("profile", wanted);
            }
            if (Desk.alone) {
                Desk.expect(entry);
                cover.show({ id: entry, name: game.title, icon: game.cover });
            } else {
                toast.show(qsTr("%1 is starting …").arg(game.title), false);
            }
        }
        function onFinished(game: var, seconds: int): void {
            window.played = ({});
            cover.close();
            window.restoreProfile();
            if (seconds < 5)
                toast.show(qsTr("%1 ended right away").arg(game.title), true);
        }
        function onFailed(title: string): void { toast.show(qsTr("%1 could not be started").arg(title), true); }
        function onAway(game: var): void { toast.show(qsTr("The NAS with %1 does not answer").arg(game.title), true); }
        function onDistant(game: var): void {
            if (Transfers.current.name === game.path.split("/").pop()) {
                toast.show(Fmt.transfer(Transfers.current), false);
                return;
            }
            menuBox.ask(game.title, qsTr("It lies on the NAS. On the deck it goes on even if the Wi-Fi does not."), [
                { id: "fetch", icon: "download", label: qsTr("Fetch it to the deck"), detail: qsTr("%1, then it plays from there").arg(Fmt.bytes(game.size)) },
                { id: "play", icon: "play", label: qsTr("Play right away"), detail: qsTr("Loads over the network") }
            ], id => id === "fetch" ? Games.fetch(game.path) : Games.start(game.path, true));
        }
        function onMissing(game: var, player: string, cores: var): void {
            if (Emulators.canFetch(game.console)) {
                confirm.ask(qsTr("RetroArch needs a core for %1").arg(game.consoleName), qsTr("%1 comes from buildbot.libretro.com, where RetroArch gets it from as well. It is a few megabytes, then the game starts.").arg(cores[0]), qsTr("Get it"), () => {
                    window.wanted = game.path;
                    Emulators.fetch(game.console);
                    toast.show(qsTr("The core is being fetched …"), false);
                }, true);
                return;
            }
            const name = { ppsspp: "PPSSPP", mgba: "mGBA", dolphin: "Dolphin", scummvm: "ScummVM" }[player] ?? "RetroArch";
            confirm.ask(qsTr("Nothing here plays %1").arg(game.consoleName), qsTr("%1 can do it, you find it among the programs.").arg(name), qsTr("Show"), () => window.open("catalog"), true);
        }
    }
    Binding { target: Covers; property: "on"; value: Prefs.covers }
    Connections {
        target: Covers
        function onFinished(found: int, offline: bool): void {
            if (found > 0)
                toast.show(qsTr("%n cover(s) found", "", found), false);
        }
    }
    // The game that waits for its core.
    property string wanted: ""
    Connections {
        target: Emulators
        function onFetched(): void {
            const game = window.wanted;
            window.wanted = "";
            Games.start(game);
        }
        function onFetchFailed(system: string, reason: string): void {
            window.wanted = "";
            toast.show(reason === "missing" ? qsTr("There is no core for this processor") : reason === "offline" ? qsTr("The server cannot be reached") : reason === "disk" ? qsTr("The core could not be saved") : qsTr("The core arrived damaged"), true);
        }
        function onFitted(name: string, on: bool, reason: string): void {
            toast.show(reason === "running" ? qsTr("%1 is still open. Close it first.").arg(name) : reason !== "" ? qsTr("The settings of %1 could not be changed").arg(name) : on ? qsTr("%1 fits the deck now").arg(name) : qsTr("%1 has its old settings back").arg(name), reason !== "");
        }
    }
    // A game stands still while something else is in front. One that streams
    // would lose its connection.
    readonly property var gameWindow: Games.running.entry ? openWindow(Games.running.entry) : undefined
    property bool leaving: false
    readonly property bool gameLeft: Prefs.pauseGames && Desk.alone && !!gameWindow && !gameWindow.active && !leaving && Games.running.console !== "stream"
    onGameLeftChanged: {
        if (!gameLeft)
            Games.paused = false;
    }
    // It has to hear first that nobody presses its buttons any more.
    Timer { interval: 700; running: window.gameLeft && !Games.paused; onTriggered: Games.paused = true }
    // Asked to close, it needs its time to save.
    Timer { interval: 15000; running: window.leaving; onTriggered: window.leaving = false }
    Connections {
        target: Desk
        function onClosing(id: int): void {
            if (window.gameWindow?.id === id)
                window.leaving = true;
        }
    }
    Binding { target: Games; property: "folders"; value: Prefs.gameFolders }
    Binding { target: Streams; property: "watched"; value: window.active && window.route === "stream" }
    Binding { target: Streams; property: "wishes"; value: ({ size: Prefs.streamSize, fps: Prefs.streamFps, rate: Prefs.streamRate, codec: Prefs.streamCodec }) }
    Connections {
        target: Streams
        function onUnreachable(name: string): void { window.tell(qsTr("%1 did not wake up").arg(name), true); }
        function onFailed(name: string): void { toast.show(qsTr("%1 could not be started").arg(name), true); }
    }
    Binding { target: Backup; property: "target"; value: Prefs.backupTarget; when: !Session.simulated }
    Binding { target: Backup; property: "parts"; value: Prefs.backupParts }
    Binding { target: Backup; property: "daily"; value: Prefs.backupDaily }
    Binding { target: Backup; property: "apps"; value: Daemon.apps.filter(a => a.installed).map(a => a.id) }
    Binding { target: Backup; property: "gameFolders"; value: Games.places.filter(p => !p.startsWith("/media/")) }
    Binding { target: Backup; property: "projectFolders"; value: Projects.places }
    Binding { target: Backup; property: "held"; value: !!Games.running.path }
    Connections {
        target: Backup
        // Once is enough, the settings show the rest.
        property bool complained: false
        function onFinished(what: string, before: string, quietly: bool): void {
            complained = false;
            if (what === "save" && !quietly)
                window.tell(qsTr("The backup is ready"), false);
            else if (what === "restore")
                window.settleRestored(before);
        }
        function onFailed(reason: string, quietly: bool): void {
            if (reason === "stopped" || (quietly && complained))
                return;
            complained = quietly;
            const known = { target: qsTr("The place for the backup cannot be reached"), space: qsTr("There is not enough room for the backup"), nothing: qsTr("There is nothing to save yet"), broken: qsTr("This backup cannot be read") };
            window.tell(known[reason] ?? qsTr("The backup did not work: %1").arg(reason), true);
        }
    }
    Binding { target: Remote; property: "on"; value: Prefs.remote && (Desk.alone || Session.simulated) }
    Binding { target: Remote; property: "layout"; value: (Prefs.keyLayout || Daemon.host.keyboard?.split("/")[0]) ?? "" }
    // What the last program has copied, but nothing from before somebody came.
    property string copied
    Connections {
        target: Desk
        function onCopied(text: string): void { if (Remote.watched) window.copied = text; }
    }
    Binding {
        target: Remote
        property: "facts"
        value: {
            const facts = { accent: String(Theme.night.accent), volume: Math.round(Audio.volume * 100), muted: Audio.muted,
                player: { available: Player.available, playing: Player.playing, title: Player.title, artist: Player.artist } };
            if (Remote.watched && window.copied !== "")
                facts.clip = window.copied;
            return facts;
        }
    }
    Connections {
        target: Remote
        function onArrived(name: string, kind: string): void {
            // A screen that is off shows nothing to others either.
            Idle.wake();
            Desk.used();
            Player.refresh();
            if (kind === "screen")
                window.tell(qsTr("%1 sees this screen").arg(name), false);
        }
        function onVisitorsChanged(): void { if (!Remote.watched) window.copied = ""; }
        function onMedia(what: string): void { what === "next" ? Player.next() : what === "previous" ? Player.previous() : Player.playPause(); }
        function onVolume(change: int): void {
            if (change === 0)
                Audio.muted = !Audio.muted;
            else
                Audio.volume = Math.max(0, Math.min(1, Audio.volume + change / 100));
        }
        function onGo(where: string): void {
            if (where !== "home")
                Desk.Key(where);
            else if (!window.active)
                Desk.Home();
            else if (!window.dialog && !setup.active)
                window.open("start");
        }
        function onClip(text: string): void {
            window.copied = text;
            Desk.copy(text);
        }
        function onNoScreen(reason: string): void {
            Remote.look();
            window.tell(reason === "missing" ? qsTr("A small program is missing to show the screen. The page “Remote” installs it.") : qsTr("The screen could not be shown: %1").arg(reason), true);
        }
    }
    Binding { target: Exchange; property: "games"; value: Games.home }
    Binding { target: Exchange; property: "plain"; value: Prefs.transferPlain }
    Binding { target: Tunnels; property: "homes"; value: Prefs.tunnelHomes }
    Binding { target: Tunnels; property: "away"; value: Prefs.tunnelAway }
    Connections {
        target: Tunnels
        function onSwitched(name: string, on: bool): void {
            window.tell(on ? qsTr("Foreign network, the tunnel %1 is on").arg(name) : qsTr("At home, the tunnel %1 is off").arg(name), false);
        }
        function onFailed(name: string, reason: string): void {
            window.tell(reason === "text" ? qsTr("%1 describes no tunnel for WireGuard").arg(name) : qsTr("The tunnel %1 does not work: %2").arg(name).arg(reason), true);
        }
    }
    Connections {
        target: Exchange
        function onArrived(name: string, place: string, system: string): void {
            window.tell(qsTr("%1 has arrived").arg(name), false);
            if (place === "games")
                Games.refresh();
        }
        function onBroken(name: string): void { window.tell(qsTr("%1 did not arrive completely").arg(name), true); }
        function onText(text: string): void {
            window.phoneText = text;
            if (window.active)
                window.copyPhoneText();
            else
                window.tell(qsTr("Text from the phone waits in Pi-Deck"), false);
        }
        function onFailed(reason: string): void { toast.show(reason === "network" ? qsTr("The deck is in no network a phone could reach") : qsTr("The exchange could not be started"), true); }
    }
    Binding { target: Projects; property: "folders"; value: Prefs.projectFolders }
    Connections {
        target: Projects
        function onDone(what: string, name: string, path: string): void {
            window.tell(({ pull: qsTr("%1 is up to date"), push: qsTr("%1 is uploaded"), clone: qsTr("%1 is there"), make: qsTr("%1 is ready") }[what] ?? "%1").arg(name), false);
        }
        function onFailed(name: string, error: string): void { window.tell(name + ": " + error, true); }
    }
    // Touch buttons without a game, for the self test.
    property bool padShown: false
    Binding {
        target: Desk
        property: "pad"
        value: {
            if (window.padShown)
                return PadLayouts.usual("gb");
            const game = window.played;
            if (!game.path)
                return ({});
            const wish = game.pad ?? "auto";
            return wish === "on" || (wish === "auto" && Controllers.names.length === 0) ? PadLayouts.of(game, Games.pads) : ({});
        }
    }
    Binding { target: ControllerMaps; property: "prefs"; value: Prefs }
    Binding { target: ControllerMaps; property: "programs"; value: Programs }
    // While the buttons are tried out, they do nothing else.
    Binding { target: Controllers; property: "steering"; value: window.active && Prefs.controller && window.dialog !== controllerBox }
    Binding { target: Controllers; property: "swapped"; value: Prefs.controllerSwap }
    Binding {
        target: Desk
        property: "mapping"
        value: {
            const front = Desk.windows.find(w => w.active);
            return front && Controllers.names.length > 0 ? ControllerMaps.wanted(front.program || front.app, !!window.played.path) : ({});
        }
    }
    Connections {
        target: Controllers
        function onUsed(): void {
            Idle.wake();
            Desk.used();
        }
        // Like the handle at the edge.
        function onHomePressed(): void {
            if (Prefs.controller)
                Desk.alone ? Desk.openMenu() : window.active ? quickMenu.shown ? quickMenu.close() : quickMenu.open() : undefined;
        }
    }
    Connections {
        target: Drives
        function onMounted(id: string, name: string, path: string, asked: bool): void {
            if (!asked)
                window.tell(qsTr("%1 is there, see Files").arg(name), false);
        }
        function onEjected(name: string): void { window.tell(qsTr("%1 can be pulled out now").arg(name), false); }
        function onFailed(name: string, error: string): void { toast.show(name + ": " + error, true); }
    }
    Binding { target: Drives; property: "eager"; value: Desk.alone && Prefs.mountDrives }
    Connections {
        target: Transfers
        function onFinished(job: var): void {
            const slow = job.kind === "copy" || job.kind === "move" || job.kind === "unpack" || job.kind === "pack";
            const text = job.state === "failed" ? (job.file ? job.file + ": " : "") + job.error : job.state === "done" && slow ? qsTr("Done: %1").arg(job.count > 1 ? qsTr("%n thing(s)", "", job.count) : job.name) : "";
            if (!text)
                return;
            window.tell(text, job.state === "failed");
        }
        function onFailed(file: string, error: string): void { toast.show(file + ": " + error, true); }
    }
    Connections {
        target: Session
        function onFailed(message: string): void { toast.show(message, true); }
    }
}
