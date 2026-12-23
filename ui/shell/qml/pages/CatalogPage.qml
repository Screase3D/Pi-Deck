import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal confirmRequested(string title, string text, string action, var callback)
    signal offerRequested(string title, string text, string action, var callback)
    signal noticeRequested(string text)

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
        if (working)
            return;
        if (app.installed) {
            confirmRequested(qsTr("Remove %1?").arg(app.name),
                app.origin === "flathub" ? qsTr("Your saves and settings stay in your home folder.")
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
            if (preview.exact)
                text = qsTr("%n package(s)", "", count) + (size ? ", " + qsTr("%1 to download").arg(size) : "") + ". " + qsTr("The history takes it back completely.");
            else if (Daemon.apps.find(a => a.id === id)?.origin === "flathub")
                text = qsTr("Comes from Flathub. The first program from there also brings a runtime of several hundred megabytes.");
            else
                text = qsTr("Comes straight from the maker, who also adds a source for updates.");
            page.offerRequested(qsTr("Install %1?").arg(Fmt.appName(id)), text, qsTr("Install"), () => Daemon.installApp(id));
        }
        function onFailed(action: string): void { page.asked = ""; }
    }

    Segmented {
        anchors { right: parent.right; rightMargin: Theme.margin }
        y: 10
        padding: 13
        options: [
            { value: "games", label: qsTr("Games") },
            { value: "web", label: qsTr("Internet") },
            { value: "media", label: qsTr("Media") },
            { value: "code", label: qsTr("Code") },
            { value: "tools", label: qsTr("Tools") },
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
        anchors { fill: parent; topMargin: 60; leftMargin: Theme.margin - 8; rightMargin: Theme.margin - 12 }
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
