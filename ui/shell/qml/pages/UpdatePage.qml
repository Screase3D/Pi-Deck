import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    readonly property var hints: [
        { key: "Enter", label: qsTr("Choose") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: qsTr("From github.com/Screase3D/Pi-Deck-Companion")

    readonly property var update: Daemon.update
    readonly property var offered: update.offered
    readonly property string phase: update.phase ?? "idle"
    readonly property bool busy: phase !== "idle"
    // The daemon is newer than this program, which still runs the old files.
    readonly property bool outdated: !!update.installed && update.installed !== Session.version

    // Updates of the system: nothing asked yet, or the answer.
    property var found: null
    property bool looking: false
    readonly property int count: found ? found.upgrade.length + (found.install?.length ?? 0) : 0
    readonly property bool upgrading: Daemon.appStatus.phase === "upgrading"
    signal newsRequested
    signal confirmRequested(string title, string text, string action, var callback)

    Panel {
        id: main
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68 }
        height: 422

        Column {
            id: title
            x: 16; y: 16
            width: parent.width - 32
            spacing: 4
            DeckText {
                width: parent.width
                color: Theme.quiet
                text: page.phase === "checking" ? qsTr("Asking GitHub …")
                    : page.phase === "downloading" ? qsTr("Downloading, %1 %").arg(page.update.progress ?? 0)
                    : page.phase === "installing" ? qsTr("Installing, the service restarts for this")
                    : page.offered ? qsTr("New version available") : page.update.checked ? qsTr("Up to date") : qsTr("Installed")
            }
            DeckText {
                text: "Pi-Deck " + (page.offered?.version ?? page.update.installed ?? Session.version)
                font.family: Theme.display
                font.weight: Font.ExtraBold
                font.pixelSize: 40
                font.letterSpacing: -1
            }
        }
        SlashMeter {
            id: progress
            anchors { left: title.left; right: title.right; top: title.bottom; topMargin: 14 }
            visible: page.phase === "downloading" || page.phase === "installing"
            height: 26
            bars: 40
            value: page.phase === "installing" ? 1 : (page.update.progress ?? 0) / 100
            colors: [Theme.accent]
            limits: []
        }
        Flickable {
            id: scroll
            anchors { left: title.left; right: title.right; top: progress.visible ? progress.bottom : title.bottom; topMargin: 16; bottom: buttons.top; bottomMargin: 14 }
            contentWidth: width
            contentHeight: notes.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            activeFocusOnTab: contentHeight > height
            Behavior on contentY { enabled: !scroll.moving; NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }
            Keys.onDownPressed: event => {
                event.accepted = !atYEnd;
                contentY = Math.min(contentHeight - height, contentY + 60);
            }
            Keys.onUpPressed: event => {
                event.accepted = !atYBeginning;
                contentY = Math.max(0, contentY - 60);
            }
            DeckText {
                id: notes
                width: parent.width
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                lineHeight: 1.3
                // The text comes from the network, so it is never read as markup.
                textFormat: Text.PlainText
                color: page.update.fault ? Theme.errorText : Theme.text
                text: page.update.fault ? Fmt.updateFault(page.update.fault)
                    : page.outdated ? qsTr("Version %1 is installed. This window still shows %2, start it again to finish.").arg(page.update.installed).arg(Session.version)
                    : page.offered ? (page.offered.notes || qsTr("No notes for this version.")).replace(/^#+\s*/gm, "").replace(/\*\*/g, "").replace(/^\s*[-*] /gm, "•  ")
                    : qsTr("New versions appear here. Nothing is installed without your consent.")
            }
        }
        Row {
            id: buttons
            anchors { left: title.left; bottom: parent.bottom; bottomMargin: 16 }
            spacing: 10
            DeckButton {
                height: 58
                fontSize: 17
                primary: true
                visible: page.outdated && !page.busy
                text: qsTr("Start Pi-Deck again")
                onClicked: Session.restartShell()
            }
            DeckButton {
                height: 58
                fontSize: 17
                primary: true
                visible: !!page.offered && !page.outdated
                enabled: !page.busy && Daemon.connected
                text: page.offered ? qsTr("Install (%1)").arg(Fmt.unit(page.offered.size / 1048576, 1, "MB")) : ""
                onClicked: Daemon.installUpdate()
            }
            DeckButton {
                height: 58
                fontSize: 16
                enabled: !page.busy && Daemon.connected
                text: qsTr("Check now")
                onClicked: Daemon.checkForUpdate()
            }
            DeckButton {
                height: 58
                fontSize: 16
                objectName: "showNews"
                text: qsTr("What is new")
                onClicked: page.newsRequested()
            }
        }
    }

    Panel {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: main.top }
        width: 316
        height: 422
        Column {
            x: 16; y: 14
            width: parent.width - 32
            Heading { text: qsTr("Versions"); height: 32 }
            ValueRow { width: parent.width; label: qsTr("Installed"); value: page.update.installed ?? Fmt.none }
            ValueRow { width: parent.width; label: qsTr("Interface"); value: Session.version }
            ValueRow { width: parent.width; label: qsTr("Last checked"); value: page.update.checked ? Fmt.moment(page.update.checked) : qsTr("not yet") }
        }
        Rectangle { anchors { left: parent.left; right: parent.right; margins: 16 } y: 158; height: 1; color: Theme.line }
        Column {
            x: 16; y: 172
            width: parent.width - 32
            spacing: 4
            Heading { text: qsTr("Operating system"); height: 32 }
            DeckText {
                width: parent.width
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                color: Theme.quiet
                lineHeight: 1.2
                text: page.upgrading ? qsTr("Installing. Please do not switch off now.")
                    : page.looking ? qsTr("Asking the sources …")
                    : !page.found ? qsTr("Security fixes and new versions of all programs.")
                    : page.count === 0 ? qsTr("Everything is up to date.")
                    : qsTr("%n update(s)", "", page.count) + ", " + Fmt.unit(page.found.download / 1048576, 0, "MB") + "\n" + page.found.upgrade.slice(0, 5).join(", ") + (page.found.upgrade.length > 5 ? " …" : "")
            }
            SlashMeter {
                width: parent.width
                visible: page.upgrading
                height: 26
                bars: 22
                value: (Daemon.appStatus.progress ?? 0) / 100
                colors: [Theme.accent]
                limits: []
            }
        }
        DeckButton {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
            height: 52
            primary: page.count > 0
            enabled: Daemon.connected && !page.looking && (Daemon.appStatus.phase ?? "idle") === "idle"
            text: page.count > 0 ? qsTr("Install updates") : qsTr("Look for updates")
            onClicked: {
                if (page.count === 0) {
                    page.looking = true;
                    Daemon.previewUpgrade();
                    return;
                }
                page.confirmRequested(qsTr("Update the system?"), qsTr("This cannot be taken back. You can go on using the deck meanwhile, but keep it on power. After a new kernel, restart once."),
                    qsTr("Update"), () => Daemon.upgradeSystem());
            }
        }
    }
    Connections {
        target: Daemon
        function onUpgradePreviewed(preview: var): void {
            page.looking = false;
            page.found = preview;
        }
        function onFailed(action: string): void { if (action === "upgrade") page.looking = false; }
        function onUpgradeFinished(): void { page.found = null; }
    }
}
