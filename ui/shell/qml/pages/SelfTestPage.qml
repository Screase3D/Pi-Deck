import QtQuick
import PiDeck

// Goes through everything once and says what really works on this deck. The
// daemon looks at the hardware, the rest happens here.
Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal openRequested(string id)
    signal toldRequested(string text)
    signal noticeRequested(string text)
    signal examRequested(string kind, var question, var callback)
    // Shows the touch buttons for a moment.
    signal padRequested(bool shown)
    readonly property var hints: [
        { key: "Enter", label: working ? qsTr("Stop") : qsTr("Choose") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: working ? qsTr("The fan and the profile change for a moment") : ""
    readonly property Item entry: start

    readonly property var remote: ["software", "parts", "sensors", "power", "fan", "undo", "trial", "watchdog", "ssd", "disk", "switches", "secrets", "services", "packages", "time", "online", "shares", "health"]
    readonly property var local: ["session", "graphics", "load", "wifi", "bluetooth", "exchange", "gamepad", "picture", "backup", "emulators", "claude"]
    readonly property var asked: ["edges", "touch", "keys", "sound", "camera"]
    readonly property var all: remote.concat(local, asked)

    // Answers by their id.
    property var answers: ({})
    property var waiting: []
    property string current: ""
    readonly property bool working: current !== ""
    readonly property var given: all.filter(id => answers[id])
    readonly property bool finished: !working && given.length > 0
    function count(outcome: string): int { return given.filter(id => answers[id].outcome === outcome).length; }

    onShownChanged: {
        if (shown) {
            Backup.refresh();
            Daemon.loadTweaks();
            Chat.refresh();
        } else {
            stop();
        }
    }

    function begin(ids: var): void {
        const rest = Object.assign({}, answers);
        ids.forEach(id => delete rest[id]);
        answers = rest;
        waiting = ids;
        next();
    }
    function stop(): void {
        waiting = [];
        if (current === "gamepad")
            padRequested(false);
        current = "";
    }
    function next(): void {
        if (waiting.length === 0) {
            current = "";
            return;
        }
        const id = waiting[0];
        waiting = waiting.slice(1);
        current = id;
        list.positionViewAtIndex(all.indexOf(id), ListView.Contain);
        perform(id);
    }
    function settle(id: string, outcome: string, reason: string, facts: string): void {
        if (id !== current)
            return;
        const one = {};
        one[id] = { outcome: outcome, reason: reason, facts: facts };
        answers = Object.assign({}, answers, one);
        // A moment to see it, and never one inside the other.
        pause.restart();
    }
    Timer { id: pause; interval: 60; onTriggered: page.next() }

    function perform(id: string): void {
        if (remote.includes(id)) {
            Daemon.selfTest(id);
            return;
        }
        switch (id) {
        case "session": {
            const screen = Desk.outputs.find(o => o.on);
            if (!Desk.alone)
                settle(id, "skipped", "desktop", "");
            else if (!screen)
                settle(id, "failed", "no-helper", "");
            else
                settle(id, "passed", "", [screen.name, screen.mode ? screen.mode[0] + " × " + screen.mode[1] + ", " + Math.round(screen.mode[2] / 1000) + " Hz" : ""].filter(t => t).join(", "));
            break;
        }
        case "graphics":
            film.restart();
            break;
        case "wifi":
            if (Network.kind === "wifi")
                settle(id, Network.strength >= 40 ? "passed" : "doubt", Network.strength >= 40 ? "" : "weak", Network.strength + " %" + (Network.band ? ", " + Fmt.unit(Network.band, 1, "GHz") : ""));
            else
                settle(id, Network.kind === "ethernet" ? "passed" : "failed", Network.kind === "ethernet" ? "" : "offline", Network.kind);
            break;
        case "bluetooth":
            settle(id, !Bluetooth.present ? "failed" : Bluetooth.on ? "passed" : "skipped", !Bluetooth.present ? "missing" : Bluetooth.on ? "" : "off", "");
            break;
        case "exchange": {
            const gate = (Daemon.tweaks.tweaks ?? []).find(t => t.id === "phone-door") ?? ({ on: false, possible: false });
            Exchange.look();
            const reason = Network.kind === "" || Network.kind === "none" ? "offline" : gate.possible && !gate.on ? "firewall" : Exchange.detour !== "" ? "tunnel" : "";
            settle(id, reason === "" ? "passed" : reason === "offline" ? "skipped" : "doubt", reason, reason === "tunnel" ? Exchange.detour : "");
            break;
        }
        case "backup": {
            const last = Backup.list[0];
            const days = last ? Math.floor((Date.now() - new Date(last.time).getTime()) / 86400000) : 0;
            if (!last)
                settle(id, "skipped", "never", "");
            else
                settle(id, days > 7 ? "doubt" : "passed", days > 7 ? "old" : "", Qt.formatDateTime(new Date(last.time), "yyyy-MM-dd hh:mm"));
            break;
        }
        case "emulators": {
            const found = Programs.list.filter(p => /ppsspp|retroarch|dolphin-emu|mgba|scummvm|dosbox|moonlight/i.test(p.id)).map(p => p.name);
            settle(id, found.length > 0 ? "passed" : "skipped", found.length > 0 ? "" : "none", found.join(", "));
            break;
        }
        case "claude":
            settle(id, Chat.state === "ready" ? "passed" : Chat.state === "signed-out" ? "doubt" : "skipped", Chat.state === "ready" ? "" : Chat.state === "signed-out" ? "signed-out" : "missing", "");
            break;
        case "picture":
            if (Desk.alone || Session.simulated)
                Exam.run(id);
            else
                settle(id, "skipped", "desktop", "");
            break;
        case "gamepad":
            padRequested(true);
            Exam.run(id);
            break;
        case "load":
        case "sound":
        case "camera":
            Exam.run(id);
            break;
        case "touch":
            if (!Session.touch && !Session.simulated) {
                settle(id, "skipped", "missing", "");
                break;
            }
            examRequested("touch", { title: qsTr("Touch the circles"), text: qsTr("One after the other, always the one that moves.") }, found => page.answered(id, found));
            break;
        case "keys":
            examRequested("keys", { title: qsTr("Press these keys"), text: qsTr("In any order. Esc skips this.") }, found => page.answered(id, found));
            break;
        case "edges":
            examRequested("edges", { title: qsTr("Do you see the whole frame?"), text: qsTr("All four sides, and fine lines instead of grey areas in the corners.") }, found => page.answered(id, found));
            break;
        }
    }
    // What the user has said.
    function answered(id: string, found: var): void {
        const facts = pending.id === id ? pending.facts : "";
        if (found === "again")
            perform(id);
        else if (found === "skip")
            settle(id, "skipped", "left-out", "");
        else if (found === "yes")
            settle(id, "passed", "", facts);
        else if (found === "no")
            settle(id, "failed", "seen", facts);
        else
            settle(id, found.outcome, found.reason, found.facts);
    }
    property var pending: ({})
    function take(answer: var): void {
        const id = answer.id;
        if (id !== current)
            return;
        pending = answer;
        if (id === "gamepad")
            padRequested(false);
        if (id === "fan" && answer.reason === "listen")
            examRequested("question", { title: qsTr("Did you hear the fan?"), text: qsTr("It ran at full speed for four seconds, then slowly for four seconds."), again: true }, found => page.answered(id, found));
        else if (id === "sound" && answer.outcome === "ask")
            examRequested("question", { title: qsTr("Did you hear three tones?"), text: qsTr("First on the left, then on the right, then on both sides."), again: true }, found => page.answered(id, found));
        else if (id === "camera" && answer.outcome === "ask")
            examRequested("question", { title: qsTr("Is the photo right?"), text: qsTr("Sharp, the right way up and with natural colours."), picture: answer.picture, again: true }, found => page.answered(id, found));
        else
            settle(id, answer.outcome, answer.reason, answer.facts);
    }
    Connections {
        target: Daemon
        function onSelfTested(answer: var): void { page.take(answer); }
    }
    Connections {
        target: Exam
        function onAnswered(answer: var): void {
            if (answer.id === "graphics")
                page.renderer = answer.facts;
            else
                page.take(answer);
        }
        function onReported(path: string, text: string): void {
            page.writing = false;
            if (page.wish === "copy") {
                Session.copy(text);
                page.toldRequested(qsTr("The report is in the clipboard"));
            } else if (path === "") {
                page.noticeRequested(qsTr("The report could not be written"));
            } else {
                // Opens the door as well.
                Exchange.offer([path]);
                page.openRequested("transfer");
            }
        }
    }

    // Something has to move to find out how smooth it is.
    property string renderer
    FrameMeter { id: meter; window: page.current === "graphics" ? page.Window.window : null }
    Timer {
        id: film
        interval: 2600
        onRunningChanged: {
            if (running) {
                page.renderer = "";
                Exam.askRenderer(page.Window.window);
            }
        }
        onTriggered: {
            const rate = meter.rate;
            const software = /llvmpipe|softpipe|swrast|^software$/i.test(page.renderer) && !Session.simulated;
            const slow = rate > 0 && rate < 45;
            page.settle("graphics", software ? "failed" : slow ? "doubt" : "passed", software ? "software" : slow ? "slow" : "", [page.renderer, rate > 0 ? qsTr("%1 fps").arg(rate) : ""].filter(t => t).join(", "));
        }
    }

    // For the phone or the clipboard.
    property bool writing: false
    property string wish
    function report(where: string): void {
        wish = where;
        writing = true;
        const words = { passed: qsTr("ok"), doubt: qsTr("unclear"), failed: qsTr("failed"), skipped: "–" };
        Exam.report(given.map(id => {
            const a = answers[id];
            return { title: Fmt.check(id), result: words[a.outcome], facts: [a.facts, a.reason].filter(t => t).join("; ") };
        }));
    }

    Panel {
        id: main
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68 }
        height: 422
        ListView {
            id: list
            anchors { fill: parent; margins: 1 }
            clip: true
            keyNavigationEnabled: false
            boundsBehavior: Flickable.StopAtBounds
            cacheBuffer: 3000
            model: page.all
            delegate: Item {
                id: row
                required property int index
                required property string modelData
                readonly property var answer: page.answers[modelData] ?? null
                readonly property bool running: page.current === modelData
                readonly property string outcome: answer ? answer.outcome : ""
                width: list.width
                height: 54
                activeFocusOnTab: page.finished
                readonly property int focusMargin: -4
                Accessible.role: Accessible.Button
                Accessible.name: title.text + ", " + detail.text
                Accessible.onPressAction: row.again()
                function again(): void {
                    if (!page.working)
                        page.begin([modelData]);
                }
                Keys.onPressed: event => {
                    if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key) && !event.isAutoRepeat) {
                        event.accepted = true;
                        row.again();
                    }
                }
                Rectangle { visible: row.index > 0; x: 16; width: parent.width - 32; height: 1; color: Theme.line }
                Rectangle {
                    id: mark
                    x: 16
                    anchors.verticalCenter: parent.verticalCenter
                    width: 26; height: 26; radius: 13
                    color: row.outcome === "passed" ? Theme.accent : "transparent"
                    border { width: 2; color: row.running ? Theme.accent : row.outcome === "passed" ? Theme.accent : row.outcome === "failed" ? Theme.error : row.outcome === "doubt" ? Theme.accentLight : Theme.line }
                    Glyph { anchors.centerIn: parent; visible: ["passed", "failed", "doubt"].includes(row.outcome); name: row.outcome === "passed" ? "check" : row.outcome === "failed" ? "close" : "warning"; size: 17; tone: row.outcome === "passed" ? Theme.accentText : row.outcome === "failed" ? Theme.error : Theme.accentLight }
                    Rectangle { anchors.centerIn: parent; visible: row.outcome === "skipped"; width: 10; height: 2; color: Theme.quiet }
                    Rectangle {
                        anchors.centerIn: parent
                        width: 10; height: 10; radius: 5
                        color: Theme.accent
                        visible: row.running
                        SequentialAnimation on opacity {
                            running: row.running && Theme.motion
                            loops: Animation.Infinite
                            NumberAnimation { from: 1; to: 0.2; duration: 380 }
                            NumberAnimation { from: 0.2; to: 1; duration: 380 }
                        }
                    }
                }
                DeckText {
                    id: title
                    anchors { left: mark.right; leftMargin: 14; verticalCenter: parent.verticalCenter }
                    width: 178
                    text: Fmt.check(row.modelData)
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                    color: row.answer || row.running ? Theme.text : Theme.quiet
                }
                DeckText {
                    id: detail
                    anchors { left: title.right; leftMargin: 8; right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
                    text: {
                        if (!row.answer)
                            return "";
                        const why = Fmt.checkReason(row.modelData, row.answer.reason);
                        return row.answer.outcome === "passed" ? row.answer.facts : [why, row.answer.facts].filter(t => t).join(" ");
                    }
                    color: row.outcome === "failed" ? Theme.errorText : row.outcome === "doubt" ? Theme.text : Theme.quiet
                    font.pixelSize: 13
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    lineHeight: 0.95
                }
                Tap { enabled: page.finished; onHit: row.again() }
            }
        }
    }

    Column {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: main.top }
        width: 300
        spacing: Theme.gap
        Panel {
            width: parent.width
            height: words.height + 32
            Column {
                id: words
                x: 16; y: 16
                width: parent.width - 32
                spacing: 10
                Heading {
                    width: parent.width
                    font.pixelSize: 19
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    text: page.working ? Fmt.check(page.current) + " …" : !page.finished ? qsTr("Does everything work?") : page.count("failed") > 0 ? page.count("failed") === 1 ? qsTr("One thing does not work") : qsTr("%1 things do not work").arg(page.count("failed")) : page.count("doubt") > 0 ? qsTr("Nothing is broken") : qsTr("Everything works")
                }
                SlashMeter {
                    width: parent.width
                    height: 16
                    bars: page.all.length
                    colors: [Theme.accent]
                    limits: []
                    visible: page.working
                    value: page.given.length / page.all.length
                }
                DeckText {
                    width: parent.width
                    wrapMode: Text.Wrap
                    elide: Text.ElideNone
                    lineHeight: 1.2
                    color: Theme.quiet
                    font.pixelSize: 15
                    text: !page.working && !page.finished ? qsTr("Takes about two minutes. The deck checks most of it alone, at the end it asks you about the screen, keys, sound and camera. Nothing is changed for good.")
                        : qsTr("%1 fine, %2 unclear, %3 failed, %4 left out").arg(page.count("passed")).arg(page.count("doubt")).arg(page.count("failed")).arg(page.count("skipped"))
                }
                DeckButton {
                    id: start
                    objectName: "start"
                    width: parent.width
                    height: 50
                    primary: !page.finished
                    enabled: Daemon.connected || page.working
                    icon: page.working ? "stop" : page.finished ? "refresh" : "play"
                    text: page.working ? qsTr("Stop") : page.finished ? qsTr("Everything again") : qsTr("Start")
                    onClicked: page.working ? page.stop() : page.begin(page.all)
                }
            }
        }
        Panel {
            width: parent.width
            height: send.height + 32
            visible: page.finished
            Column {
                id: send
                x: 16; y: 14
                width: parent.width - 32
                spacing: 7
                Heading { text: qsTr("Report"); font.pixelSize: 19 }
                DeckText {
                    width: parent.width
                    wrapMode: Text.Wrap
                    elide: Text.ElideNone
                    lineHeight: 1.2
                    color: Theme.quiet
                    font.pixelSize: 14
                    text: qsTr("Results and hardware, without names, addresses or passwords. Touch a line to repeat it.")
                }
                DeckButton {
                    objectName: "phone"
                    width: parent.width
                    height: 44
                    primary: true
                    icon: "phone"
                    enabled: !page.writing
                    text: qsTr("To the phone")
                    onClicked: page.report("phone")
                }
                DeckButton {
                    objectName: "copy"
                    width: parent.width
                    height: 44
                    icon: "copy"
                    enabled: !page.writing
                    text: qsTr("Copy")
                    onClicked: page.report("copy")
                }
            }
        }
    }
}
