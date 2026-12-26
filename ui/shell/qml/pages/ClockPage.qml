import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal confirmRequested(string title, string text, string action, var callback)

    readonly property var hints: [
        { key: "Enter", label: qsTr("Choose") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: boot.foreign?.length ? qsTr("config.txt has lines of its own: %1").arg(boot.foreign.join(", ")) : ""

    readonly property var boot: Daemon.boot
    readonly property var limits: Daemon.bootLimits
    readonly property var running: boot.running ?? {}
    readonly property var trial: boot.trial
    readonly property bool trialRuns: trial?.running ?? false
    readonly property var test: boot.test ?? {}
    readonly property var tuner: boot.tuner
    readonly property bool usable: Daemon.connected && (boot.available ?? false)
    readonly property bool searching: !!tuner && tuner.stage !== "finished"
    readonly property bool restarting: boot.restart_in !== undefined && boot.restart_in !== null
    readonly property bool busy: searching || restarting || (test.running ?? false)

    readonly property int stockArm: limits.stock_arm_mhz ?? 2400
    readonly property int stockGpu: limits.stock_gpu_mhz ?? 960

    // What the controls show. Follows the deck until the user changes it.
    property int arm: stockArm
    property int millivolts: 0
    property int gpu: stockGpu
    property bool pcie: false
    property bool usb: false
    property bool pages: false
    property bool edited: false

    readonly property var draft: {
        const config = { "voltage-mv": millivolts, "pcie-gen3": pcie, "usb-full-current": usb, "small-pages": pages };
        if (arm !== stockArm)
            config["arm-mhz"] = arm;
        if (gpu !== stockGpu)
            config["gpu-mhz"] = gpu;
        return config;
    }
    readonly property bool draftIsStock: arm === stockArm && gpu === stockGpu && millivolts === 0 && !pcie && !usb && !pages
    readonly property bool different: Fmt.boot(draft) !== Fmt.boot(boot.trial?.config ?? boot.saved)

    function load(): void {
        if (edited || !boot.saved)
            return;
        const from = boot.trial?.config ?? boot.saved;
        arm = from["arm-mhz"] ?? stockArm;
        millivolts = from["voltage-mv"] ?? 0;
        gpu = from["gpu-mhz"] ?? stockGpu;
        pcie = !!from["pcie-gen3"];
        usb = !!from["usb-full-current"];
        pages = !!from["small-pages"];
    }
    function edit(change: var): void {
        edited = true;
        change();
        if (!different)
            edited = false;
    }
    onBootChanged: load()
    Component.onCompleted: load()

    function begin(): void {
        if (draftIsStock) {
            edited = false;
            Daemon.change("boot", {});
            return;
        }
        confirmRequested(qsTr("Restart with %1?").arg(Fmt.boot(draft)),
            qsTr("The new values count for one start only. If the deck hangs, switch it off and on again and everything is as before."),
            qsTr("Trial start"), () => {
                edited = false;
                Daemon.tryBoot(draft);
            });
    }
    function search(): void {
        confirmRequested(qsTr("Look for the highest clock?"),
            qsTr("Pi-Deck raises the clock in steps of 100 MHz and checks each one under full load. The deck restarts by itself many times, that takes about half an hour. Save your work and leave the power connected. If the screen stays dark for more than two minutes, switch it off and on again, the search goes on by itself."),
            qsTr("Start searching"), () => Daemon.searchClock(3000, 45));
    }

    DeckButton {
        anchors { right: parent.right; rightMargin: Theme.margin }
        y: 10
        enabled: page.usable && (page.searching || !page.busy)
        text: page.searching ? qsTr("Stop searching") : page.tuner ? qsTr("Search again") : qsTr("Find the limit")
        onClicked: page.searching ? Daemon.cancelBoot() : page.search()
    }

    Panel {
        id: main
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68 }
        height: 422

        Item {
            id: headline
            x: 16; y: 10
            width: parent.width - 32
            height: 58
            DeckText {
                id: number
                anchors.bottom: parent.bottom
                // What the kernel really runs at, whatever config.txt says.
                readonly property int mhz: Daemon.snapshot.cpu?.max_mhz ?? page.running["arm-mhz"] ?? page.stockArm
                text: Fmt.number(mhz / 1000, mhz % 100 ? 2 : 1)
                font.family: Theme.display
                font.weight: Font.ExtraBold
                font.pixelSize: 50
                font.letterSpacing: -2
            }
            Heading {
                id: unit
                anchors { left: number.right; leftMargin: 12; baseline: number.baseline }
                text: "GHz"
                font.pixelSize: 22
            }
            DeckText {
                anchors { left: unit.right; leftMargin: 12; right: parent.right; baseline: number.baseline }
                color: page.edited && page.different ? Theme.accent : Theme.quiet
                font.weight: page.edited && page.different ? Font.DemiBold : Font.Normal
                text: {
                    if (page.edited && page.different && !page.busy)
                        return page.draftIsStock ? qsTr("now, then the regular clock again") : qsTr("now, %1 after the trial start").arg(Fmt.boot(page.draft));
                    if (page.restarting)
                        return qsTr("restarting in %1 s").arg(page.boot.restart_in);
                    if (page.searching)
                        return page.test.running ? qsTr("testing %1 GHz").arg(Fmt.number(page.tuner.mhz / 1000, 1)) : qsTr("the search goes on in a moment");
                    if (page.trialRuns)
                        return page.tuner?.best ? qsTr("found, on trial until you keep it") : qsTr("on trial, until the next restart");
                    if (page.boot.restart_needed)
                        return qsTr("after a restart: %1").arg(Fmt.boot(page.boot.saved));
                    if (page.boot.last)
                        return qsTr("last trial with %1: %2").arg(Fmt.boot(page.boot.last.config)).arg(Fmt.verdict(page.boot.last.verdict));
                    return Object.keys(page.running).length && Fmt.boot(page.running) !== Fmt.boot({}) ? Fmt.boot(page.running) : qsTr("the regular clock");
                }
            }
        }

        // From the regular clock up to the highest one that is worth trying.
        Row {
            id: bars
            readonly property var clocks: {
                const list = [];
                const top = Math.max(3000, ...(page.tuner?.steps ?? []).map(s => s.mhz));
                for (let mhz = page.stockArm; mhz <= top; mhz += 100)
                    list.push(mhz);
                return list;
            }
            anchors { left: headline.left; right: headline.right; top: headline.bottom; topMargin: 6; bottom: strip.top; bottomMargin: 14 }
            spacing: 12
            opacity: page.tuner ? 1 : 0.5
            Repeater {
                model: bars.clocks
                ClockBar {
                    required property int modelData
                    required property int index
                    width: (bars.width - bars.spacing * (bars.clocks.length - 1)) / bars.clocks.length
                    height: bars.height
                    mhz: modelData
                    level: 0.38 + 0.62 * index / Math.max(1, bars.clocks.length - 1)
                    step: page.tuner?.steps.find(s => s.mhz === modelData) ?? null
                    active: page.searching && page.tuner.mhz === modelData
                    progress: page.test.running ? page.test.elapsed / Math.max(1, page.test.seconds) : 0
                }
            }
        }

        Rectangle {
            id: strip
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 1 }
            height: 80
            color: "transparent"
            Rectangle { x: 16; width: parent.width - 32; height: 1; color: Theme.line }
            Column {
                anchors { left: parent.left; leftMargin: 16; right: testButtons.left; rightMargin: 16; verticalCenter: parent.verticalCenter }
                spacing: 4
                DeckText {
                    width: parent.width
                    text: page.test.running ? qsTr("Stress test, %1 of %2 s").arg(page.test.elapsed).arg(page.test.seconds)
                        : page.test.verdict ? qsTr("Stress test: %1").arg(Fmt.verdict(page.test.verdict)) : qsTr("Stress test")
                    color: page.test.verdict && !["passed", "cancelled"].includes(page.test.verdict) ? Theme.errorText : Theme.text
                    font.weight: Font.DemiBold
                }
                DeckText {
                    width: parent.width
                    text: page.test.rounds > 0 ? qsTr("%1 checks, %2 errors, at most %3").arg(Fmt.number(page.test.rounds, 0)).arg(page.test.errors).arg(Fmt.temperature(page.test.peak_c))
                                               : qsTr("Loads all cores and checks their arithmetic")
                    color: Theme.quiet
                    font.pixelSize: 14
                }
            }
            Row {
                id: testButtons
                anchors { right: parent.right; rightMargin: 15; verticalCenter: parent.verticalCenter }
                spacing: 6
                DeckButton {
                    visible: !!page.test.running && !page.searching
                    text: qsTr("Stop")
                    onClicked: Daemon.cancelBoot()
                }
                Repeater {
                    model: [2, 10, 30]
                    DeckButton {
                        required property int modelData
                        visible: !page.test.running && !page.searching
                        enabled: page.usable && !page.busy
                        padding: 14
                        text: qsTr("%1 min").arg(modelData)
                        onClicked: Daemon.stressTest(modelData * 60)
                    }
                }
            }
        }
    }

    Panel {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: main.top }
        width: 316
        height: 422
        Column {
            x: 16; y: 12
            width: parent.width - 32
            spacing: 6
            enabled: page.usable && !page.busy
            opacity: enabled ? 1 : 0.6
            Stepper {
                width: parent.width; height: 48
                label: qsTr("Processor clock")
                value: Fmt.unit(page.arm, 0, "MHz")
                canLess: page.arm > 1500
                canMore: page.arm < (page.limits.arm_mhz ?? 3200)
                onLess: page.edit(() => page.arm -= 50)
                onMore: page.edit(() => page.arm += 50)
            }
            Stepper {
                width: parent.width; height: 48
                label: qsTr("Voltage")
                value: "+" + page.millivolts + " mV"
                canLess: page.millivolts > 0
                canMore: page.millivolts < (page.limits.voltage_mv ?? 60)
                onLess: page.edit(() => page.millivolts -= 5)
                onMore: page.edit(() => page.millivolts += 5)
            }
            Stepper {
                width: parent.width; height: 48
                label: qsTr("GPU clock")
                value: Fmt.unit(page.gpu, 0, "MHz")
                canLess: page.gpu > 500
                canMore: page.gpu < (page.limits.gpu_mhz ?? 1200)
                onLess: page.edit(() => page.gpu -= 20)
                onMore: page.edit(() => page.gpu += 20)
            }
            Item { width: 1; height: 2 }
            ChoiceRow {
                objectName: "pcie"
                width: parent.width; height: 44
                buttonHeight: 32
                padding: 12
                // Gen 2 is what the Pi does by itself.
                label: qsTr("SSD, PCIe")
                options: [{ value: false, label: "Gen 2" }, { value: true, label: "Gen 3" }]
                current: page.pcie
                onPicked: value => page.edit(() => page.pcie = value)
            }
            SwitchRow {
                width: parent.width; height: 44
                label: qsTr("USB with full current")
                on: page.usb
                onToggled: page.edit(() => page.usb = !page.usb)
            }
            SwitchRow {
                width: parent.width; height: 44
                enabled: page.boot.small_pages_possible ?? false
                label: qsTr("4K kernel")
                on: page.pages
                onToggled: page.edit(() => page.pages = !page.pages)
            }
        }
        Row {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 14 }
            height: 52
            spacing: 8
            DeckButton {
                visible: page.restarting || page.trialRuns && !page.searching && !page.edited
                width: page.restarting ? parent.width : (parent.width - 8) / 2
                height: parent.height
                padding: 0
                text: page.restarting ? qsTr("Stop the restart (%1)").arg(page.boot.restart_in) : qsTr("Drop")
                onClicked: {
                    if (page.restarting) {
                        Daemon.cancelBoot();
                        return;
                    }
                    page.confirmRequested(qsTr("Back to the old values?"), qsTr("The deck restarts for this."), qsTr("Restart"), () => {
                        Daemon.cancelBoot();
                        Session.reboot();
                    });
                }
            }
            DeckButton {
                visible: page.trialRuns && !page.searching && !page.edited && !page.restarting
                width: (parent.width - 8) / 2
                height: parent.height
                padding: 0
                primary: true
                fontSize: 17
                text: qsTr("Keep")
                onClicked: Daemon.keepBoot()
            }
            DeckButton {
                // The saved values wait for a restart.
                visible: !page.restarting && !page.edited && (page.boot.restart_needed ?? false)
                width: parent.width
                height: parent.height
                primary: true
                fontSize: 17
                text: qsTr("Restart")
                onClicked: page.confirmRequested(qsTr("Restart the deck?"), qsTr("Open programs are closed."), qsTr("Restart"), () => Session.reboot())
            }
            DeckButton {
                visible: !page.restarting && (page.edited || !page.trialRuns && !page.boot.restart_needed || page.searching)
                width: parent.width
                height: parent.height
                primary: page.different
                fontSize: 17
                enabled: page.usable && !page.busy && page.different
                text: page.draftIsStock && page.different ? qsTr("Back to regular") : qsTr("Trial start")
                onClicked: page.begin()
                // Nothing on the right counts before this.
                SequentialAnimation on scale {
                    running: page.shown && page.edited && page.different && !page.busy && Theme.motion
                    loops: 3
                    NumberAnimation { to: 1.03; duration: 260; easing.type: Easing.InOutQuad }
                    NumberAnimation { to: 1; duration: 260; easing.type: Easing.InOutQuad }
                    PauseAnimation { duration: 500 }
                }
            }
        }
    }
    DeckText {
        anchors.centerIn: main
        width: main.width - 100
        visible: Daemon.connected && page.boot.available === false
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        text: qsTr("This only works on a Raspberry Pi 5.")
        font.weight: Font.DemiBold
    }
}
