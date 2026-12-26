import QtQuick
import PiDeck

// What Pi-Deck shows and does while other programs are in front. The helper of
// the session draws it, here it is decided.
Item {
    id: onTop

    // Notices for the user inside Pi-Deck.
    signal said(string text, bool bad)

    function reading(id: string): var {
        const now = Daemon.snapshot;
        switch (id) {
        case "clock": return { text: Fmt.clock(now.cpu?.mhz), tone: "accent" };
        case "temperature": return { text: Fmt.temperature(now.temp_c), tone: (now.temp_c ?? 0) >= 80 ? "error" : "text" };
        case "cpu": return { text: "CPU " + Fmt.percent(now.cpu?.usage) };
        case "gpu": return { text: "GPU " + Fmt.percent(now.gpu_usage) };
        case "memory": return { text: "RAM " + Fmt.gigabytes(now.memory?.used_mb) };
        case "power": return { text: Fmt.watts(now.power?.total_w) };
        case "fan": return { text: qsTr("Fan %1").arg(Fmt.percent(now.fan?.percent)), tone: "quiet" };
        case "time": return { text: Qt.formatTime(new Date(), "hh:mm"), tone: "quiet" };
        }
        return null;
    }

    // Whoever sits at the deck always sees that somebody else is looking.
    readonly property var readings: (Remote.watched ? [{ text: qsTr("Seen from elsewhere"), tone: "accent" }] : [])
        .concat(Prefs.overlay && Daemon.connected ? Prefs.overlayItems.map(id => reading(id)).filter(r => r) : [])

    Binding {
        target: Desk
        property: "look"
        value: ({ accent: String(Theme.accent), quiet: Prefs.quiet, bright: Prefs.dressOthers ? Theme.bright : null })
    }
    Binding {
        target: Desk
        property: "keepsClips"
        value: Prefs.clipHistory
    }
    Binding {
        target: Desk
        property: "values"
        value: onTop.readings.length > 0 ? { corner: Prefs.overlayCorner, readings: onTop.readings } : ({})
    }

    // The bar shows what belongs to the deck, the helper adds the workspaces
    // and the name of the window.
    property string now
    readonly property var barItems: {
        const items = [];
        if (Remote.watched)
            items.push({ id: "remote", icon: "eye", tone: "accent" });
        if (Recorder.running)
            items.push({ id: "film", icon: "video", tone: "error" });
        if (Desk.unread > 0)
            items.push({ id: "bell", icon: "bell", text: String(Desk.unread), tone: "accent" });
        else if (Prefs.quiet)
            items.push({ id: "bell", icon: "bell-off", tone: "quiet" });
        if (Tunnels.on)
            items.push({ id: "tunnel", icon: "lock", tone: "quiet" });
        if (Audio.muted)
            items.push({ id: "sound", icon: "sound-off", tone: "quiet" });
        if (Network.wifiOn && Network.kind === "wifi")
            items.push({ id: "wifi", icon: "wifi", tone: "quiet" });
        const value = Daemon.connected ? reading(Prefs.headline) : null;
        if (value)
            items.push(Object.assign({ id: "value" }, value, { tone: value.tone === "error" ? "error" : "quiet" }));
        if (Timers.list.length > 0)
            items.push({ id: "clock", icon: "timer", text: Fmt.countdown(rest), tone: "accent" });
        else if (Timers.alarm.on)
            items.push({ id: "clock", icon: "alarm", tone: "quiet" });
        items.push({ id: "clock", text: now });
        return items;
    }
    property int rest: 0
    Timer {
        // A timer counts in seconds, everything else in minutes.
        interval: 1000
        running: Prefs.bar && Desk.alone
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            onTop.now = Qt.formatTime(new Date(), "hh:mm");
            if (Timers.list.length > 0)
                onTop.rest = Math.max(0, Math.ceil((Timers.list[0].ends - Date.now()) / 1000));
        }
    }
    Binding {
        target: Desk
        property: "bar"
        value: Prefs.bar && Desk.alone ? { bottom: Prefs.barBottom, items: onTop.barItems } : ({})
    }
    Connections {
        target: Desk
        function onBarTouched(id: string): void {
            switch (id) {
            case "clock": Desk.Key("today"); break;
            case "spaces": Desk.Key("spaces"); break;
            case "film": onTop.film(); break;
            default: Desk.Key("menu");
            }
        }
    }

    // Between two hours, also over midnight.
    property int hour: new Date().getHours()
    readonly property bool evening: Prefs.nightFrom < Prefs.nightUntil
        ? hour >= Prefs.nightFrom && hour < Prefs.nightUntil : hour >= Prefs.nightFrom || hour < Prefs.nightUntil
    readonly property bool warm: Prefs.nightLight === "on" || (Prefs.nightLight === "evening" && evening)
    Timer {
        interval: 30000
        running: Prefs.nightLight === "evening"
        repeat: true
        onTriggered: onTop.hour = new Date().getHours()
    }
    Binding {
        target: Desk
        property: "warmth"
        value: onTop.warm ? Prefs.nightWarmth : 0
    }
    Binding {
        target: Tint
        property: "chosen"
        value: ({ saturation: Prefs.tintSaturation, contrast: Prefs.tintContrast, black: Prefs.tintBlack, mid: Prefs.tintMid, red: Prefs.tintRed, green: Prefs.tintGreen, blue: Prefs.tintBlue })
    }
    Binding {
        target: Tint
        property: "means"
        value: Desk.means
    }
    Connections {
        target: Desk
        function onMeansChanged(): void { Prefs.tintMeans = Object.keys(Desk.means).filter(m => Desk.means[m]).join(" ") || "none"; }
    }
    Binding {
        target: Tint
        property: "level"
        value: Backlight.picture
    }
    Binding {
        target: Desk
        property: "colours"
        value: Tint.colours
    }

    // The program has to be back on the screen first.
    Timer {
        id: shutter
        interval: 450
        property bool edit: false
        onTriggered: Desk.takePicture(edit)
    }
    function takePicture(edit: bool): void {
        shutter.edit = edit;
        shutter.restart();
    }
    // To be edited right away.
    signal taken(string path)

    Timer {
        id: slate
        interval: 450
        onTriggered: Recorder.toggle()
    }
    function film(): void { Recorder.running ? Recorder.toggle() : slate.restart(); }
    Connections {
        target: Recorder
        function onStarted(): void { Desk.showLevel("video", 1, qsTr("Recording")); }
        function onStopping(): void { Desk.showLevel("stop", 0, qsTr("Recording ends")); }
        function onFinished(path: string): void { Session.notify(qsTr("Recording saved"), path.replace(/^.*\/([^/]+\/[^/]+)$/, "$1"), false); }
        function onFailed(reason: string): void {
            const text = reason === "missing" ? qsTr("Recording needs the package wf-recorder") : qsTr("The recording did not work: %1").arg(reason);
            Session.notify("Pi-Deck", text, true);
        }
    }

    function changeVolume(by: real): void {
        if (Audio.muted)
            Audio.muted = false;
        Audio.volume = Math.max(0, Math.min(1, Math.round((Audio.volume + by) * 20) / 20));
        showVolume();
    }
    function showVolume(): void {
        Desk.showLevel(Audio.muted ? "sound-off" : "sound", Audio.muted ? 0 : Audio.volume, Audio.muted ? qsTr("Mute") : Fmt.percent(Audio.volume * 100));
    }
    function changeBrightness(by: real): void {
        if (!Backlight.available)
            return;
        Backlight.level = Math.max(0.05, Math.min(1, Backlight.level + by));
        Desk.showLevel("brightness", Backlight.level, Fmt.percent(Backlight.level * 100));
    }

    Connections {
        target: Desk
        function onKeyPressed(name: string): void {
            switch (name) {
            case "volume-up": onTop.changeVolume(0.05); break;
            case "volume-down": onTop.changeVolume(-0.05); break;
            case "volume-mute":
                Audio.muted = !Audio.muted;
                onTop.showVolume();
                break;
            case "brightness-up": onTop.changeBrightness(0.1); break;
            case "brightness-down": onTop.changeBrightness(-0.1); break;
            case "picture": Desk.takePicture(); break;
            case "cutout": Desk.takePicture(true); break;
            case "film": onTop.film(); break;
            case "keyboard": Desk.keyboard = !Desk.keyboard; break;
            case "values": Prefs.overlay = !Prefs.overlay; break;
            case "play": Player.playPause(); break;
            case "next": Player.next(); break;
            case "previous": Player.previous(); break;
            }
        }
        function onPictureTaken(path: string, saved: bool, edit: bool): void {
            if (edit)
                onTop.taken(path);
            else if (saved)
                Session.offer(qsTr("Picture saved"), path.replace(/^.*\/([^/]+\/[^/]+)$/, "$1"), path, ["edit", qsTr("Edit"), "phone", qsTr("To the phone")]);
            else
                onTop.said(qsTr("The picture could not be saved"), true);
        }
    }
}
