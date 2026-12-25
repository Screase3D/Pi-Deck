import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal confirmRequested(string title, string text, string action, var callback)
    signal offerRequested(string title, string text, string action, var callback)
    signal noticeRequested(string text)
    signal installRequested(string id)
    // Set by the window: what waits for its turn.
    property var queue: []

    readonly property var hints: [
        { key: "Enter", label: qsTr("Install or remove") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property var job: Daemon.appStatus
    readonly property bool working: job.phase !== undefined && job.phase !== "idle"

    property string group: "games"
    readonly property var apps: Daemon.apps.filter(a => a.group === group)
    // Waiting for apt to say what would happen.
    property string asked

    function choose(app: var): void {
        if (queue.includes(app.id) || (working && (app.installed || job.app === app.id)))
            return;
        if (app.installed) {
            confirmRequested(qsTr("Remove %1?").arg(app.name),
                app.id === "steam" ? qsTr("Client and games stay in your home folder. The command “pideckctl steam remove” removes the client.") : app.origin === "flathub" ? qsTr("Your saves and settings stay in your home folder.")
                                         : qsTr("Packages that only %1 needed go too. Your own files stay.").arg(app.name),
                qsTr("Remove"), () => Daemon.removeApp(app.id));
            return;
        }
        asked = app.id;
        Daemon.previewApp(app.id);
    }
    Connections {
        target: Daemon
        function onPreviewed(id: string, preview: var): void {
            if (page.asked !== id || !page.shown)
                return;
            page.asked = "";
            const size = preview.download > 0 ? Fmt.unit(preview.download / 1000000, 0, "MB") : "";
            const count = preview.install?.length ?? 0;
            if (preview.remove?.length) {
                page.noticeRequested(qsTr("%1 does not fit, it would remove: %2").arg(Fmt.appName(id)).arg(preview.remove.join(", ")));
                return;
            }
            let text;
            if (preview.exact && id !== "steam")
                text = qsTr("%n package(s)", "", count) + (size ? ", " + qsTr("%1 to download").arg(size) : "") + ". " + qsTr("The history takes it back completely.");
            else if (Daemon.apps.find(a => a.id === id)?.origin === "flathub")
                text = qsTr("Comes from Flathub. The first program from there also brings a runtime of several hundred megabytes.");
            else if (id === "wine")
                text = qsTr("Hangover, a Wine for this processor, straight from its project on GitHub. The checksum is compared. About 5 GB with the folder for Windows. Without updates by itself.");
            else if (id === "steam")
                text = qsTr("Valve only has a beta for this processor and does not support it. It is fetched at the first start. Light games may run, for all others streaming is better.");
            else
                text = qsTr("Comes straight from the maker, who also adds a source for updates.");
            page.offerRequested(qsTr("Install %1?").arg(Fmt.appName(id)), text, qsTr("Install"), () => page.installRequested(id));
        }
        function onFailed(action: string): void { page.asked = ""; }
    }

    Segmented {
        x: Theme.margin
        y: 66
        options: [
            { value: "games", label: qsTr("Games") },
            { value: "web", label: qsTr("Internet") },
            { value: "office", label: qsTr("Everyday") },
            { value: "media", label: qsTr("Media") },
            { value: "code", label: qsTr("Code") },
            { value: "tools", label: qsTr("Tools") },
            { value: "services", label: qsTr("Services") },
            { value: "desktops", label: qsTr("Desktops") }
        ]
        current: page.group
        onPicked: value => {
            if (value !== page.group && Theme.motion)
                swap.restart();
            page.group = value;
        }
    }
    GridView {
        id: grid
        anchors { fill: parent; topMargin: 118; leftMargin: Theme.margin - 8; rightMargin: Theme.margin - 12 }
        topMargin: 8
        leftMargin: 8
        bottomMargin: 12
        clip: true
        keyNavigationEnabled: false
        cellWidth: Math.floor((width - 8) / 4)
        cellHeight: 128
        cacheBuffer: 2000
        model: page.apps
        delegate: Item {
            required property var modelData
            width: grid.cellWidth
            height: grid.cellHeight
            CatalogCard {
                anchors { fill: parent; rightMargin: 12; bottomMargin: 12 }
                app: parent.modelData
                waiting: page.queue.includes(app.id)
                opacity: page.asked === app.id ? 0.6 : 1
                onActivated: page.choose(app)
            }
        }
        NumberAnimation { id: swap; target: grid; property: "opacity"; from: 0; to: 1; duration: Theme.normal }
    }
    DeckText {
        x: Theme.margin
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 14
        width: parent.width - 2 * Theme.margin
        visible: page.group === "desktops"
        text: qsTr("A new desktop can be chosen on the login screen.")
        color: Theme.quiet
        font.pixelSize: 15
    }
    DeckText {
        anchors.centerIn: parent
        visible: Daemon.apps.length === 0
        text: qsTr("The system service does not answer.")
        color: Theme.quiet
    }
}
