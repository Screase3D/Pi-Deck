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
        { id: "tuning", label: qsTr("Tuning"), pages: [{ id: "fan", label: qsTr("Fan") }, { id: "power", label: qsTr("Power") }] },
        { id: "apps", label: qsTr("Programs"), pages: [{ id: "apps", label: qsTr("Programs") }] },
        { id: "system", label: qsTr("System"), pages: [{ id: "monitor", label: qsTr("Monitor") }, { id: "history", label: qsTr("History") }, { id: "updates", label: qsTr("Updates") }] }
    ]
    readonly property var pages: ({
        start: "pages/StartPage.qml", fan: "pages/FanPage.qml", power: "pages/PowerPage.qml", apps: "pages/AppsPage.qml",
        monitor: "pages/MonitorPage.qml", history: "pages/HistoryPage.qml", updates: "pages/UpdatePage.qml"
    })
    property string route: "start"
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
    function refocus(): void {
        if (setup.active)
            return;
        // A page can name the item to begin with.
        if (page.item?.entry)
            page.item.entry.forceActiveFocus();
        else if (!Navigator.enter(page.item))
            stage.forceActiveFocus();
    }

    // The focused item can disappear, for example with the entry it belongs to.
    // Looked at a moment later, because every change passes through this state.
    readonly property bool focusLost: [null, stage, contentItem].includes(activeFocusItem)
    function recoverFocus(): void {
        if (focusLost && active && Navigator.keyboard && !confirm.visible && !quickMenu.visible)
            refocus();
    }
    onActiveFocusItemChanged: Qt.callLater(recoverFocus)

    // For the test that looks at every page.
    function screenshotPages(): var {
        return Object.keys(pages).concat(["quickmenu", "setup"]);
    }
    function showForScreenshot(name: string): void {
        quickMenu.visible = name === "quickmenu";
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

        readonly property Item scope: confirm.visible ? confirm : quickMenu.visible ? quickMenu : setup.active ? setup.item : stage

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
                if (confirm.visible)
                    confirm.close();
                else if (quickMenu.visible)
                    quickMenu.close();
                else if (!setup.active)
                    window.open("start");
                break;
            case Qt.Key_M:
            case Qt.Key_Menu:
                if (setup.active || confirm.visible || event.isAutoRepeat)
                    break;
                if (quickMenu.visible)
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

        Loader {
            id: page
            anchors { left: parent.left; right: parent.right; top: window.route === "start" ? parent.top : header.bottom; bottom: footer.top }
            source: window.pages[window.route]
            onLoaded: Qt.callLater(window.refocus)
        }
        Connections {
            target: page.item
            ignoreUnknownSignals: true
            function onOpenRequested(id: string): void { window.open(id); }
            function onConfirmRequested(title: string, text: string, action: string, callback: var): void {
                confirm.ask(title, text, action, callback);
            }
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
            visible: window.area.pages.length > 1
            pages: window.area.pages
            current: window.route
            onOpened: id => window.open(id)
        }
        FooterBar {
            id: footer
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            hints: page.item?.hints ?? []
            note: page.item?.note ?? ""
            onMenuRequested: quickMenu.open()
        }

        // The service is gone. Old readings must not look like current ones.
        Rectangle {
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
            anchors.fill: parent
            onClosed: window.refocus()
            onConfirmRequested: (title, text, action, callback) => confirm.ask(title, text, action, callback)
        }
        ConfirmBox {
            id: confirm
            anchors.fill: parent
            onClosed: window.refocus()
        }
        Toast {
            id: toast
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 8 }
        }
    }

    Connections {
        target: Navigator
        function onTabPressed(back: bool): void {
            if (!setup.active && !quickMenu.visible && !confirm.visible)
                window.step(back ? -1 : 1);
            else
                Navigator.move(stage.scope, back ? Qt.Key_Up : Qt.Key_Down);
        }
    }
    Connections {
        target: Daemon
        function onDone(action: string, entry: real): void {
            if (action === "undo")
                toast.show(qsTr("Taken back"), false);
            else if (action === "check")
                toast.show(Daemon.update.offered ? qsTr("Version %1 is available").arg(Daemon.update.offered.version) : qsTr("Pi-Deck is up to date"), false);
            else if (action === "change" && entry > 0)
                toast.show(qsTr("Applied"), false);
        }
        function onFailed(action: string, kind: string, message: string): void {
            toast.show(Fmt.failure(kind, message), true);
        }
    }
    Connections {
        target: Programs
        function onStarted(name: string): void { toast.show(qsTr("%1 is starting …").arg(name), false); }
        function onFailed(name: string): void { toast.show(qsTr("%1 could not be started").arg(name), true); }
    }
    Connections {
        target: Session
        function onFailed(message: string): void { toast.show(message, true); }
    }
}
