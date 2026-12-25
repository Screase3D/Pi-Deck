import QtQuick
import PiDeck

// Everything about one program, and the button that installs it.
Item {
    id: sheet

    property bool shown: false
    // What the page has given, `Store.sheet` knows more.
    property var app: ({})
    property var queue: []
    signal confirmRequested(string title, string text, string action, var callback)
    signal noticeRequested(string text)
    signal installRequested(string id)
    signal launchRequested(string id)
    signal closed

    readonly property var more: Store.sheet
    readonly property var sources: more.sources?.length ? more.sources : app.sources ?? []
    // Programs of the catalogue have their own way to be installed.
    readonly property var ours: Daemon.apps.find(a => a.id === app.app || a.pick !== undefined && sources.some(s => s.pick === a.pick)) ?? null
    property string picked
    readonly property string pick: sources.some(s => s.pick === picked) ? picked : there || (ours?.pick ?? sources[0]?.pick ?? "")
    readonly property var source: sources.find(s => s.pick === pick) ?? ({})
    // The one that is installed.
    readonly property string there: Store.stamp >= 0 ? sources.find(s => Store.has(s.pick))?.pick ?? "" : ""
    readonly property bool installed: ours && (ours.pick === undefined || ours.pick === pick) ? ours.installed || there !== "" : there !== "" && there === pick
    // As the system service calls it.
    readonly property string wanted: ours && (ours.pick === undefined || ours.pick === pick) ? ours.id : pick
    readonly property var job: Daemon.appStatus
    readonly property bool busy: job.phase !== undefined && job.phase !== "idle"
    readonly property bool working: busy && job.app === wanted
    readonly property bool waiting: queue.includes(wanted)
    readonly property string start: (more.starts ?? []).map(id => Programs.list.find(p => p.id === id)?.id ?? "").find(id => id !== "") ?? ""

    // What apt says.
    property var plan: null
    property string asked
    property bool removing: false

    function open(program: var): void {
        app = program;
        picked = "";
        plan = null;
        asked = "";
        removing = false;
        shown = true;
        scroll.contentY = 0;
        strip.positionViewAtBeginning();
        Store.open(program);
        Qt.callLater(() => (sheet.installed && sheet.start === "" ? back : action).forceActiveFocus());
    }
    function close(): bool {
        if (large.at >= 0) {
            large.at = -1;
            action.forceActiveFocus();
            return true;
        }
        if (!shown)
            return false;
        shown = false;
        Store.close();
        closed();
        return true;
    }
    function ask(): void {
        if (!shown || wanted === "" || installed || asked === wanted)
            return;
        asked = wanted;
        plan = null;
        Daemon.previewApp(wanted);
    }
    // The button has become another one, "Open" after an installation.
    onStartChanged: if (shown && installed && start !== "" && large.at < 0) Qt.callLater(() => action.forceActiveFocus())
    onWantedChanged: Qt.callLater(ask)
    onInstalledChanged: Qt.callLater(ask)
    onShownChanged: Qt.callLater(ask)

    function remove(): void {
        const name = app.name;
        if (ours && wanted === ours.id) {
            confirmRequested(qsTr("Remove %1?").arg(name),
                ours.id === "steam" ? qsTr("Client and games stay in your home folder. The command “pideckctl steam remove” removes the client.")
                    : ours.origin === "flathub" ? qsTr("Your saves and settings stay in your home folder.")
                                                : qsTr("Packages that only %1 needed go too. Your own files stay.").arg(name),
                qsTr("Remove"), () => Daemon.removeApp(ours.id));
            return;
        }
        removing = true;
        Daemon.previewRemoval([pick]);
    }
    Connections {
        target: Daemon
        function onPreviewed(id: string, preview: var): void {
            if (id === sheet.asked)
                sheet.plan = preview;
        }
        function onRemovalPreviewed(removal: var): void {
            if (!sheet.removing)
                return;
            sheet.removing = false;
            if (removal.blocked.length > 0) {
                sheet.noticeRequested(qsTr("This does not work, the deck still needs: %1").arg(removal.blocked.join(", ")));
                return;
            }
            const pick = sheet.pick;
            const lines = [];
            if (removal.also.length > 0)
                lines.push(qsTr("These do not work without it and go along: %1").arg(removal.also.slice(0, 8).join(", ") + (removal.also.length > 8 ? " …" : "")));
            lines.push(qsTr("%1 become free.").arg(Fmt.bytes(removal.frees)) + " " + qsTr("Your own files stay, and the history brings everything back."));
            sheet.confirmRequested(qsTr("Remove %1?").arg(sheet.app.name), lines.join("\n\n"), qsTr("Remove"),
                () => Daemon.carryOut({ do: "uninstall", ids: [pick] }));
        }
        function onFailed(action: string): void {
            sheet.removing = false;
            if (sheet.asked !== "" && !sheet.plan)
                sheet.plan = ({ failed: true });
        }
    }
    readonly property bool blocked: (plan?.remove?.length ?? 0) > 0
    // What the user should know before the button.
    readonly property string word: {
        if (installed)
            return "";
        if (blocked)
            return qsTr("It does not fit to this system, it would remove: %1").arg(plan.remove.slice(0, 6).join(", "));
        if (wanted === "wine")
            return qsTr("Hangover, a Wine for this processor, straight from its project on GitHub. The checksum is compared. About 5 GB with the folder for Windows. Without updates by itself.");
        if (wanted === "steam")
            return qsTr("Valve only has a beta for this processor and does not support it. It is fetched at the first start. Light games may run, for all others streaming is better.");
        if (pick.startsWith("flatpak:"))
            return qsTr("Brings everything it needs along, mostly newer than from Debian. The first program from Flathub also brings a runtime of several hundred megabytes.");
        if (pick === "")
            return qsTr("Comes straight from the maker, who also adds a source for updates.");
        if (plan?.failed)
            return qsTr("The sources of this system do not have it at the moment.");
        return qsTr("Tested by Debian, small, and updated together with the system.");
    }

    // At once, only what is visible can take the focus.
    visible: shown || opacity > 0
    enabled: shown
    opacity: shown ? 1 : 0
    transform: Translate { x: sheet.shown ? 0 : 36; Behavior on x { NumberAnimation { duration: Theme.slow; easing.type: Easing.OutCubic } } }
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    DeckButton {
        id: back
        anchors { right: parent.right; rightMargin: Theme.margin }
        y: 8
        icon: "back"
        text: qsTr("Back")
        implicitHeight: 44
        onClicked: sheet.close()
    }

    Flickable {
        id: scroll
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 62; bottom: parent.bottom }
        contentHeight: about.height + 24
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        Column {
            id: about
            width: scroll.width
            spacing: 16
            Item {
                width: parent.width
                height: 76
                Rectangle {
                    id: sign
                    y: 2
                    width: 72; height: 72; radius: 14
                    color: icon.plain ? Theme.tones[1] : "transparent"
                    ProgramIcon {
                        id: icon
                        anchors { fill: parent; margins: plain ? 18 : 0 }
                        program: ({ name: sheet.app.name ?? "", icon: String(sheet.app.icon || sheet.more.icon || "") })
                    }
                }
                Column {
                    anchors { left: sign.right; leftMargin: 16; right: parent.right; verticalCenter: sign.verticalCenter }
                    spacing: 3
                    Heading {
                        width: parent.width
                        text: sheet.app.name ?? ""
                        font.pixelSize: 25
                    }
                    DeckText {
                        width: parent.width
                        text: sheet.app.about || sheet.more.about || ""
                        font.pixelSize: 15
                        maximumLineCount: 2
                        wrapMode: Text.Wrap
                    }
                    DeckText {
                        width: parent.width
                        visible: text !== ""
                        text: (sheet.more.by ?? "") + (sheet.source.verified ? " · ✓ " + qsTr("published by its makers") : "")
                        color: Theme.quiet
                        font.pixelSize: 14
                    }
                }
            }
            ListView {
                id: strip
                width: parent.width
                height: 190
                visible: count > 0
                orientation: ListView.Horizontal
                spacing: 10
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                keyNavigationEnabled: false
                model: sheet.more.pictures ?? []
                delegate: Rectangle {
                    id: shot
                    required property var modelData
                    required property int index
                    height: strip.height
                    visible: picture.status !== Image.Error
                    width: !visible ? 0 : Math.max(140, Math.min(340, picture.status === Image.Ready ? picture.implicitWidth / Math.max(1, picture.implicitHeight) * height : 300))
                    radius: Theme.buttonRadius
                    color: Theme.raised
                    border.color: activeFocus ? Theme.accent : Theme.line
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Button
                    Accessible.name: shot.modelData.text || qsTr("Picture %1").arg(shot.index + 1)
                    Accessible.onPressAction: large.at = shot.index
                    Keys.onReturnPressed: large.at = shot.index
                    Keys.onEnterPressed: large.at = shot.index
                    Keys.onSpacePressed: large.at = shot.index
                    Image {
                        id: picture
                        anchors { fill: parent; margins: 1 }
                        source: shot.modelData.small
                        sourceSize.height: 380
                        fillMode: Image.PreserveAspectFit
                        asynchronous: true
                        opacity: status === Image.Ready ? 1 : 0
                        Behavior on opacity { NumberAnimation { duration: Theme.normal } }
                    }
                    Tap { onHit: large.at = shot.index }
                }
            }
            Text {
                width: parent.width
                visible: text !== ""
                text: sheet.more.text ?? ""
                textFormat: Text.StyledText
                wrapMode: Text.Wrap
                color: Theme.text
                linkColor: Theme.text
                font.family: Theme.body
                font.pixelSize: 15
                lineHeight: 1.3
            }
            DeckText {
                visible: !sheet.more.text && sheet.more.ready === false
                text: qsTr("Looking for more about it …")
                color: Theme.quiet
                font.pixelSize: 15
            }
        }
    }

    Column {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: parent.top; topMargin: 62 }
        width: 308
        spacing: 14
        Panel {
            width: parent.width
            height: choice.height + 32
            Column {
                id: choice
                x: 16; y: 16
                width: parent.width - 32
                spacing: 12
                Repeater {
                    model: sheet.sources.length
                    Rectangle {
                        id: origin
                        required property int index
                        readonly property var one: sheet.sources[index] ?? ({})
                        readonly property bool on: sheet.pick === one.pick
                        readonly property real size: one.disk ?? 0
                        width: choice.width
                        height: 58
                        radius: Theme.buttonRadius
                        color: Theme.raised
                        border.color: on ? Theme.accent : Theme.line
                        activeFocusOnTab: sheet.sources.length > 1
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: place.text
                        Accessible.checked: on
                        Accessible.onPressAction: sheet.picked = one.pick
                        Keys.onReturnPressed: sheet.picked = one.pick
                        Keys.onEnterPressed: sheet.picked = one.pick
                        Keys.onSpacePressed: sheet.picked = one.pick
                        Column {
                            anchors { left: parent.left; leftMargin: 14; right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
                            spacing: 2
                            DeckText {
                                id: place
                                width: parent.width
                                text: (String(origin.one.pick).startsWith("flatpak:") ? "Flathub" : "Debian") + (origin.one.version ? "  " + origin.one.version : "")
                                font.weight: Font.DemiBold
                                font.pixelSize: 16
                            }
                            DeckText {
                                width: parent.width
                                // With all it needs, if apt has said so already.
                                readonly property bool exact: origin.on && (sheet.plan?.download ?? 0) > 0 && sheet.plan.exact === true
                                readonly property real download: exact ? sheet.plan.download : origin.one.download ?? 0
                                readonly property real disk: exact && sheet.plan.disk > 0 ? sheet.plan.disk : origin.size
                                text: Store.stamp >= 0 && Store.has(origin.one.pick) ? qsTr("Installed") : download > 0 && disk > 0 ? qsTr("%1 to download, %2 on the disk").arg(Fmt.bytes(download)).arg(Fmt.bytes(disk)) : download > 0 ? qsTr("%1 to download").arg(Fmt.bytes(download)) : disk > 0 ? Fmt.bytes(disk) : "…"
                                color: Theme.quiet
                                font.pixelSize: 13
                            }
                        }
                        Tap { onHit: sheet.picked = origin.one.pick }
                    }
                }
                DeckText {
                    width: parent.width
                    visible: text !== ""
                    text: sheet.word
                    wrapMode: Text.Wrap
                    elide: Text.ElideNone
                    lineHeight: 1.2
                    color: sheet.blocked ? Theme.errorText : Theme.quiet
                    font.pixelSize: 14
                }
                DeckButton {
                    id: action
                    objectName: "action"
                    width: parent.width
                    primary: true
                    visible: !sheet.installed || sheet.working || sheet.start !== ""
                    enabled: Daemon.connected && !sheet.working && !sheet.waiting && !sheet.blocked
                    text: sheet.working ? (sheet.job.phase === "removing" ? qsTr("Being removed") : qsTr("Being installed")) + (typeof sheet.job.progress === "number" ? " · " + Fmt.unit(sheet.job.progress, 0, "%") : " …")
                        : sheet.waiting ? qsTr("Waits for its turn") : sheet.installed ? qsTr("Open") : qsTr("Install")
                    onClicked: {
                        if (sheet.installed)
                            sheet.launchRequested(sheet.start);
                        else
                            sheet.installRequested(sheet.wanted);
                    }
                }
                DeckButton {
                    objectName: "remove"
                    width: parent.width
                    visible: sheet.installed && !sheet.working
                    danger: true
                    enabled: Daemon.connected && !sheet.busy && !sheet.removing
                    text: qsTr("Remove")
                    onClicked: sheet.remove()
                }
            }
        }
        DeckText {
            width: parent.width
            visible: text !== ""
            text: [sheet.more.licence ? (sheet.more.free ? qsTr("Free software") : qsTr("Not free software")) + " · " + String(sheet.more.licence).replace(/LicenseRef-proprietary.*/, "").slice(0, 60) : "",
                   sheet.more.old ? qsTr("Nobody looks after it any more.") : ""].filter(t => t !== "").join("\n").replace(/ · $/, "")
            color: Theme.quiet
            wrapMode: Text.Wrap
            font.pixelSize: 13
        }
        DeckButton {
            visible: !!sheet.more.home
            icon: "globe"
            text: qsTr("Website")
            implicitHeight: 44
            onClicked: Programs.open(sheet.more.home)
        }
    }

    // One of the pictures, as large as it gets.
    Rectangle {
        id: large
        property int at: -1
        readonly property var pictures: sheet.more.pictures ?? []
        readonly property var one: pictures[at] ?? null
        function turn(by: int): void {
            if (pictures.length > 0)
                at = (at + by + pictures.length) % pictures.length;
        }
        anchors.fill: parent
        color: Theme.ground
        opacity: at >= 0 ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: Theme.normal } }
        onAtChanged: if (at >= 0) forward.forceActiveFocus()
        MouseArea { anchors.fill: parent; onClicked: sheet.close() }
        Image {
            // Stays while it fades out.
            anchors { fill: parent; margins: 12; bottomMargin: 68 }
            property string last
            readonly property string now: large.one?.large ?? ""
            onNowChanged: if (now !== "") last = now
            source: last
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            DeckText {
                anchors.centerIn: parent
                visible: parent.status === Image.Loading
                text: qsTr("One moment …")
                color: Theme.quiet
            }
        }
        DeckText {
            anchors { left: parent.left; leftMargin: Theme.margin; right: turns.left; rightMargin: 16; verticalCenter: turns.verticalCenter }
            text: large.one?.text ?? ""
            color: Theme.quiet
            font.pixelSize: 15
        }
        Row {
            id: turns
            anchors { right: parent.right; rightMargin: Theme.margin; bottom: parent.bottom; bottomMargin: 10 }
            spacing: Theme.buttonGap
            DeckButton { visible: large.pictures.length > 1; icon: "back"; onClicked: large.turn(-1); Accessible.name: qsTr("The picture before") }
            DeckButton { id: forward; visible: large.pictures.length > 1; icon: "forward"; onClicked: large.turn(1); Accessible.name: qsTr("The next picture") }
            DeckButton { text: qsTr("Close"); onClicked: sheet.close() }
        }
    }
}
