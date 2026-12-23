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
        { id: "tuning", label: qsTr("Tuning"), pages: [{ id: "clock", label: qsTr("Clock") }, { id: "fan", label: qsTr("Fan") }, { id: "power", label: qsTr("Power") }] },
        { id: "apps", label: qsTr("Programs"), pages: [{ id: "apps", label: qsTr("Installed") }, { id: "catalog", label: qsTr("Discover") }] },
        { id: "system", label: qsTr("System"), pages: [{ id: "monitor", label: qsTr("Monitor") }, { id: "processes", label: qsTr("Processes") }, { id: "history", label: qsTr("History") }, { id: "updates", label: qsTr("Updates") }, { id: "settings", label: qsTr("Settings") }] },
        { id: "assistant", label: qsTr("Assistant"), pages: [{ id: "check", label: qsTr("Findings") }, { id: "chat", label: qsTr("Conversation") }] }
    ]
    // Installing goes on while the user is on other pages.
    readonly property string jobNote: {
        const job = Daemon.appStatus;
        if (job.phase !== "installing" && job.phase !== "removing")
            return "";
        const text = (job.phase === "installing" ? qsTr("Installing %1") : qsTr("Removing %1")).arg(Fmt.appName(job.app));
        return text + (typeof job.progress === "number" ? " · " + Fmt.unit(job.progress, 0, "%") : " …");
    }
    readonly property var pages: ({
        start: "pages/StartPage.qml", clock: "pages/ClockPage.qml", fan: "pages/FanPage.qml", power: "pages/PowerPage.qml", apps: "pages/AppsPage.qml", catalog: "pages/CatalogPage.qml",
        check: "pages/CheckPage.qml", chat: "pages/ChatPage.qml",
        monitor: "pages/MonitorPage.qml", processes: "pages/ProcessPage.qml", settings: "pages/SettingsPage.qml", history: "pages/HistoryPage.qml", updates: "pages/UpdatePage.qml"
    })
    property string route: pages[Prefs.startPage] ? Prefs.startPage : "start"
    readonly property var area: areas.find(a => a.pages.some(p => p.id === route))

    function open(id: string): void {
        const target = areas.find(a => a.id === id)?.pages[0].id ?? id;
        if (target !== route)
            route = target;
    }
    function step(by: int): void {
        const all = areas.reduce((ids, a) => ids.concat(a.pages.map(p => p.id)), []);
        open(all[(all.indexOf(route) + by + all.length) % all.length]);
    }
    // Where the user was on each page.
    property var remembered: ({})
    function refocus(): void {
        if (setup.active)
            return;
        const last = remembered[route];
        const entry = host.page?.entry;
        if (last && last.visible && last.enabled)
            last.forceActiveFocus();
        else if (entry)
            entry.forceActiveFocus();
        else if (!Navigator.enter(host.page))
            stage.forceActiveFocus();
    }

    // The focused item can disappear, for example with the entry it belongs to.
    // Looked at a moment later, because every change passes through this state.
    readonly property bool focusLost: !activeFocusItem || !activeFocusItem.activeFocusOnTab || !activeFocusItem.visible || !activeFocusItem.enabled
    function settleFocus(): void {
        if (confirm.shown || quickMenu.shown || setup.active)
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

    // For the test that looks at every page.
    function screenshotPages(): var {
        return Object.keys(pages).concat(["quickmenu", "setup"]);
    }
    function showForScreenshot(name: string): void {
        if (name === "quickmenu")
            quickMenu.open();
        else
            quickMenu.close();
        setup.active = name === "setup";
        if (pages[name])
            open(name);
    }

    // Nothing to do while another program is in front.
    onActiveChanged: Daemon.paused = !active && visibility !== Window.Windowed

    Binding {
        target: Theme
        property: "accentName"
        value: Prefs.accent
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
        function onAsleepChanged(): void { Backlight.rest(Idle.asleep); }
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

        readonly property Item scope: confirm.shown ? confirm : quickMenu.shown ? quickMenu : setup.active ? setup.item : stage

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
                if (confirm.shown)
                    confirm.close();
                else if (quickMenu.shown)
                    quickMenu.close();
                else if (!setup.active)
                    window.open("start");
                break;
            case Qt.Key_M:
            case Qt.Key_Menu:
                if (setup.active || confirm.shown || event.isAutoRepeat)
                    break;
                if (quickMenu.shown)
                    quickMenu.close();
                else
                    quickMenu.open();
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
            function onOpenRequested(id: string): void { window.open(id); }
            function onSetupRequested(): void { setup.active = true; }
            function onConfirmRequested(title: string, text: string, action: string, callback: var): void {
                confirm.ask(title, text, action, callback);
            }
            function onOfferRequested(title: string, text: string, action: string, callback: var): void {
                confirm.ask(title, text, action, callback, true);
            }
            function onNoticeRequested(text: string): void { toast.show(text, true); }
        }
        HeaderBar {
            id: header
            width: parent.width
            tabs: window.areas
            current: window.area.id
            overPicture: window.route === "start"
            onOpened: id => window.open(id)
            onUpdateRequested: window.open("updates")
        }
        Pivot {
            x: Theme.margin
            y: header.height + 10
            // Keeps its entries while it fades out.
            readonly property bool needed: window.area.pages.length > 1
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
                function onFinished(): void {
                    Prefs.setupDone = true;
                    setup.active = false;
                    window.refocus();
                }
            }
        }
        QuickMenu {
            id: quickMenu
            objectName: "quickMenu"
            anchors.fill: parent
            onClosed: window.refocus()
            onConfirmRequested: (title, text, action, callback) => confirm.ask(title, text, action, callback)
        }
        ConfirmBox {
            id: confirm
            objectName: "confirm"
            anchors.fill: parent
            onClosed: window.refocus()
        }
        // Pulling at the right edge brings the quick menu in with the finger.
        Item {
            anchors { top: parent.top; bottom: parent.bottom; right: parent.right }
            width: 18
            enabled: Prefs.edgeSwipe && !quickMenu.shown && !setup.active && !confirm.shown
            DragHandler {
                target: null
                xAxis.enabled: true
                yAxis.enabled: false
                onActiveChanged: active ? quickMenu.grab() : quickMenu.release(-centroid.velocity.x)
                onActiveTranslationChanged: if (active) quickMenu.pull(-activeTranslation.x)
            }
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
            opacity: Idle.asleep ? 0.9 : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: Idle.asleep ? 5 * Theme.slow : Theme.normal } }
        }
    }

    Connections {
        target: Navigator
        function onTabPressed(back: bool): void {
            if (!setup.active && !quickMenu.shown && !confirm.shown)
                window.step(back ? -1 : 1);
            else
                Navigator.move(stage.scope, back ? Qt.Key_Up : Qt.Key_Down);
        }
    }
    Connections {
        target: Daemon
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
            toast.show(Fmt.failure(kind, message), true);
        }
        function onAlerted(kind: string, temperature: var): void {
            const text = Fmt.alert(kind, temperature);
            if (window.active || Session.simulated)
                toast.show(text, true);
            else if (Prefs.warnOutside)
                Session.notify("Pi-Deck", text);
        }
        function onProposed(proposal: var): void {
            if (!window.active && !Session.simulated)
                Session.notify(qsTr("The assistant has a suggestion"), Fmt.request(proposal.request));
        }
        function onAppFinished(id: string, installed: bool, fault: string): void {
            const name = Fmt.appName(id);
            toast.show(fault ? name + ": " + fault : installed ? qsTr("%1 is installed").arg(name) : qsTr("%1 is removed").arg(name), fault !== "");
            Programs.refresh();
            Chat.refresh();
        }
    }
    // A page that was empty gets something to choose.
    Connections {
        target: Daemon
        function onJournalChanged(): void { Qt.callLater(window.settleFocus); }
    }
    Connections {
        target: Programs
        function onListChanged(): void { Qt.callLater(window.settleFocus); }
        function onStarted(name: string): void { toast.show(qsTr("%1 is starting …").arg(name), false); }
        function onFailed(name: string): void { toast.show(qsTr("%1 could not be started").arg(name), true); }
    }
    Connections {
        target: Chat
        function onFailed(message: string): void { toast.show(message, true); }
    }
    Connections {
        target: Session
        function onFailed(message: string): void { toast.show(message, true); }
    }
}
