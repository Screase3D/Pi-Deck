import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    readonly property var hints: plot.grabbed
        ? [{ key: qsTr("Arrows"), label: qsTr("Move the point") }, { key: "Enter", label: qsTr("Let go") }]
        : plot.activeFocus && Navigator.keyboard
            ? [{ key: "← →", label: qsTr("Choose a point") }, { key: "Enter", label: qsTr("Grab the point") }]
            : [{ key: "Enter", label: qsTr("Choose") }, { key: "Esc", label: qsTr("Back") }]
    readonly property string note: qsTr("Points can be dragged")
    readonly property Item entry: plot

    readonly property real temperature: Daemon.snapshot.temp_c ?? 0
    readonly property var presets: Daemon.settings.presets ?? {}

    // What the page shows. Only sent when the user confirms.
    property string mode: "follow-profile"
    property var curve: ({ points: [], hysteresis: 5 })
    property bool dirty: false

    function load(): void {
        const settings = Daemon.settings;
        if (dirty || !settings.config)
            return;
        mode = settings.config.fan.mode;
        curve = settings.active_curve;
    }
    // Every change to the curve makes it the user's own.
    function edit(change: var): void {
        const next = JSON.parse(JSON.stringify(curve));
        change(next);
        curve = next;
        mode = "custom";
        dirty = true;
    }
    function choosePreset(name: string): void {
        curve = presets[name];
        mode = "custom";
        dirty = true;
    }
    function chooseMode(next: string): void {
        dirty = true;
        mode = next;
        if (next !== "custom") {
            const profile = Daemon.settings.config?.profile;
            curve = presets[{ quiet: "quiet", balanced: "normal", turbo: "cool" }[profile]] ?? curve;
        }
    }
    function apply(): void {
        dirty = false;
        Daemon.change("fan", mode === "custom" ? { mode: mode, curve: curve } : { mode: mode });
    }

    // Speed the daemon will use, including its own rules.
    function speedAt(t: real): real {
        const p = curve.points;
        if (!p.length)
            return 0;
        if (t >= 80)
            return 100;
        if (curve.off_below && t < curve.off_below)
            return 0;
        if (t <= p[0].temp)
            return p[0].speed;
        for (let i = 1; i < p.length; ++i) {
            if (t <= p[i].temp) {
                const a = p[i - 1], b = p[i];
                return a.speed + (b.speed - a.speed) * (t - a.temp) / (b.temp - a.temp);
            }
        }
        return p[p.length - 1].speed;
    }

    Component.onCompleted: load()
    Connections {
        target: Daemon
        function onSettingsChanged(): void { page.load(); }
        function onFailed(action: string): void {
            if (action === "change")
                page.load();
        }
    }

    Segmented {
        anchors { right: parent.right; rightMargin: Theme.margin }
        y: 10
        enabled: plot.usable && Daemon.connected
        options: [
            { value: "quiet", label: qsTr("Quiet") },
            { value: "normal", label: qsTr("Normal") },
            { value: "cool", label: qsTr("Cool") }
        ]
        current: ["quiet", "normal", "cool"].find(name => Fmt.sameCurve(page.curve, page.presets[name]))
        onPicked: value => page.choosePreset(value)
    }

    Panel {
        id: curvePanel
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68 }
        height: 422

        Item {
            id: plot

            readonly property bool usable: Daemon.machine.has_fan ?? false
            property int selected: 0
            property bool grabbed: false
            readonly property real x0: 58
            readonly property real x1: width - 36
            readonly property real y0: height - 44
            readonly property real y1: 24

            function px(t: real): real { return x0 + (t - 30) / 60 * (x1 - x0); }
            function py(v: real): real { return y0 - v / 100 * (y0 - y1); }

            function place(index: int, temp: real, speed: real): void {
                page.edit(next => {
                    const p = next.points;
                    const low = index > 0 ? p[index - 1].temp + 3 : 30;
                    // From 80 °C on the fan always runs at full speed.
                    const high = index < p.length - 1 ? p[index + 1].temp - 3 : 80;
                    const least = index > 0 ? p[index - 1].speed : 0;
                    const most = index < p.length - 1 ? p[index + 1].speed : 100;
                    p[index].temp = Math.round(Math.max(low, Math.min(high, temp)));
                    p[index].speed = Math.round(Math.max(least, Math.min(most, speed)));
                });
            }

            anchors.fill: parent
            activeFocusOnTab: usable
            readonly property Item focusTarget: curvePanel
            opacity: page.mode === "firmware" || !usable ? 0.35 : 1
            Accessible.role: Accessible.Chart
            Accessible.name: qsTr("Fan curve")
            onActiveFocusChanged: if (!activeFocus) grabbed = false

            Keys.onPressed: event => {
                const points = page.curve.points;
                if ([Qt.Key_Return, Qt.Key_Enter].includes(event.key)) {
                    grabbed = !grabbed;
                } else if (grabbed && event.key === Qt.Key_Escape) {
                    grabbed = false;
                } else if (grabbed && [Qt.Key_Left, Qt.Key_Right, Qt.Key_Up, Qt.Key_Down].includes(event.key)) {
                    const point = points[selected];
                    const dt = event.key === Qt.Key_Left ? -1 : event.key === Qt.Key_Right ? 1 : 0;
                    const dv = event.key === Qt.Key_Down ? -5 : event.key === Qt.Key_Up ? 5 : 0;
                    place(selected, point.temp + dt, point.speed + dv);
                } else if (event.key === Qt.Key_Left && selected > 0) {
                    --selected;
                } else if (event.key === Qt.Key_Right && selected < points.length - 1) {
                    ++selected;
                } else {
                    return;
                }
                event.accepted = true;
            }

            Repeater {
                model: [0, 25, 50, 75, 100]
                Item {
                    required property int modelData
                    y: plot.py(modelData)
                    Rectangle { x: plot.x0; width: plot.x1 - plot.x0; height: 1; color: Theme.empty }
                    DeckText {
                        anchors.verticalCenter: parent.top
                        width: plot.x0 - 8
                        horizontalAlignment: Text.AlignRight
                        text: parent.modelData + " %"
                        color: Theme.quiet
                        font.pixelSize: 14
                    }
                }
            }
            Repeater {
                model: [30, 40, 50, 60, 70, 80, 90]
                Item {
                    required property int modelData
                    x: plot.px(modelData)
                    Rectangle { y: plot.y1; width: 1; height: plot.y0 - plot.y1; color: Theme.empty }
                    DeckText {
                        anchors.horizontalCenter: parent.left
                        y: plot.y0 + 10
                        text: parent.modelData + "°"
                        color: Theme.quiet
                        font.pixelSize: 14
                    }
                }
            }
            LineShape {
                x: plot.x0
                width: plot.x1 - plot.x0
                height: plot.y0
                textureSize: Qt.size(Math.ceil(width * Theme.scale), Math.ceil(height * Theme.scale))
                color: Theme.accent
                lineWidth: 4
                fill: 0.18
                points: {
                    const at = (t, v) => Qt.point(plot.px(t) - plot.x0, plot.py(v));
                    const p = page.curve.points;
                    if (!p.length)
                        return [];
                    const line = [];
                    const off = page.curve.off_below;
                    let start = 30;
                    if (off) {
                        line.push(at(30, 0), at(off, 0));
                        start = off;
                    }
                    line.push(at(start, page.speedAt(start)));
                    for (const point of p) {
                        if (point.temp > start && point.temp < 80)
                            line.push(at(point.temp, point.speed));
                    }
                    line.push(at(80, page.speedAt(79.999)), at(80, 100), at(90, 100));
                    return line;
                }
            }

            // Where the deck is right now.
            Item {
                id: marker
                visible: page.temperature >= 30 && page.temperature <= 90
                x: plot.px(Math.max(30, Math.min(90, page.temperature)))
                Column {
                    x: -1
                    y: plot.py(Daemon.snapshot.fan?.percent ?? 0)
                    spacing: 5
                    Repeater {
                        model: Math.max(0, Math.floor((plot.y0 - parent.y) / 10))
                        Rectangle { width: 2; height: 5; color: Theme.text }
                    }
                }
                Rectangle {
                    x: -7
                    y: plot.py(Daemon.snapshot.fan?.percent ?? 0) - 7
                    width: 14; height: 14; radius: 7
                    color: Theme.text
                }
            }

            Repeater {
                model: page.curve.points.length
                Rectangle {
                    required property int index
                    readonly property var point: page.curve.points[index] ?? ({ temp: 30, speed: 0 })
                    readonly property bool chosen: plot.selected === index
                        && (plot.activeFocus && Navigator.keyboard || drag.pressed)
                    x: plot.px(point.temp) - width / 2
                    y: plot.py(point.speed) - height / 2
                    width: chosen ? 32 : 24
                    height: width
                    radius: width / 2
                    color: plot.grabbed && chosen ? Theme.accent : Theme.ground
                    border.color: chosen ? Theme.text : Theme.accent
                    border.width: 4
                    // Follows the finger directly, but glides after a key.
                    Behavior on x { enabled: !drag.pressed; NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }
                    Behavior on y { enabled: !drag.pressed; NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }
                    Behavior on width { NumberAnimation { duration: Theme.quick } }
                }
            }
            Panel {
                visible: drag.pressed || plot.grabbed
                color: Theme.raised
                width: bubble.implicitWidth + 24
                height: 36
                readonly property var point: page.curve.points[plot.selected] ?? ({ temp: 30, speed: 0 })
                x: Math.max(plot.x0, Math.min(plot.x1 - width, plot.px(point.temp) - width / 2))
                y: plot.py(point.speed) > 90 ? plot.py(point.speed) - 66 : plot.py(point.speed) + 30
                DeckText {
                    id: bubble
                    anchors.centerIn: parent
                    text: Fmt.temperature(parent.point.temp) + ", " + Fmt.percent(parent.point.speed)
                    font.weight: Font.DemiBold
                }
            }
            MouseArea {
                id: drag
                anchors.fill: parent
                enabled: plot.usable && page.mode !== "firmware"
                preventStealing: true
                property bool held: false
                onPressed: event => {
                    let best = -1, distance = 48;
                    page.curve.points.forEach((p, i) => {
                        const d = Math.hypot(plot.px(p.temp) - event.x, plot.py(p.speed) - event.y);
                        if (d < distance) {
                            distance = d;
                            best = i;
                        }
                    });
                    held = best >= 0;
                    if (held) {
                        plot.selected = best;
                        plot.forceActiveFocus();
                    } else {
                        event.accepted = false;
                    }
                }
                onPositionChanged: event => {
                    if (held)
                        plot.place(plot.selected, 30 + (event.x - plot.x0) / (plot.x1 - plot.x0) * 60,
                                   (plot.y0 - event.y) / (plot.y0 - plot.y1) * 100);
                }
                onReleased: held = false
                onCanceled: held = false
            }
        }
        DeckText {
            anchors.centerIn: parent
            width: parent.width - 120
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            visible: Daemon.connected && !plot.usable
            text: qsTr("No fan was found on the fan connector.")
            font.weight: Font.DemiBold
        }
    }

    Panel {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: curvePanel.top }
        width: 316
        height: 422

        Item {
            id: now
            x: 16; y: 16
            width: parent.width - 32
            height: 78
            Column {
                anchors.verticalCenter: parent.verticalCenter
                DeckText { text: qsTr("Fan now"); color: Theme.quiet }
                DeckText {
                    readonly property var percent: Daemon.snapshot.fan?.percent
                    text: percent === 0 ? qsTr("Off") : Fmt.percent(percent)
                    font.family: Theme.display
                    font.weight: Font.ExtraBold
                    font.pixelSize: 44
                    font.letterSpacing: -1
                }
            }
            FanIcon { anchors.right: parent.right; speed: Daemon.snapshot.fan?.percent ?? 0 }
        }
        Column {
            anchors { left: now.left; right: now.right; top: now.bottom; topMargin: 14 }
            spacing: 12
            enabled: plot.usable && Daemon.connected
            Segmented {
                width: parent.width
                stretch: true
                padding: 0
                options: [
                    { value: "follow-profile", label: qsTr("Profile") },
                    { value: "custom", label: qsTr("Own") },
                    { value: "firmware", label: qsTr("Kernel") }
                ]
                current: page.mode
                onPicked: value => page.chooseMode(value)
            }
            Stepper {
                width: parent.width
                enabled: page.mode !== "firmware"
                label: qsTr("Hysteresis")
                value: Fmt.temperature(page.curve.hysteresis)
                canLess: page.curve.hysteresis > 1
                canMore: page.curve.hysteresis < 12
                onLess: page.edit(c => c.hysteresis -= 1)
                onMore: page.edit(c => c.hysteresis += 1)
            }
            SwitchRow {
                width: parent.width
                height: 52
                enabled: page.mode !== "firmware"
                label: qsTr("Off below 45 °C")
                on: !!page.curve.off_below
                onToggled: page.edit(c => {
                    if (c.off_below)
                        delete c.off_below;
                    else
                        c.off_below = 45;
                })
            }
        }
        DeckText {
            anchors { left: now.left; right: now.right; bottom: applyButton.top; bottomMargin: 10 }
            wrapMode: Text.Wrap
            color: Theme.quiet
            font.pixelSize: 14
            text: page.mode === "firmware" ? qsTr("The kernel uses its own four steps.")
                                           : qsTr("From 80 °C on it always runs at full speed.")
        }
        DeckButton {
            id: applyButton
            anchors { left: now.left; right: now.right; bottom: parent.bottom; bottomMargin: 16 }
            height: 58
            primary: page.dirty
            fontSize: 17
            enabled: page.dirty && Daemon.connected
            text: page.dirty ? qsTr("Apply") : qsTr("Already active")
            onClicked: page.apply()
        }
    }
}
