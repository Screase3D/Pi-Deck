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
        onTriggered: Desk.takePicture()
    }
    function takePicture(): void { shutter.restart(); }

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
            case "film": onTop.film(); break;
            case "keyboard": Desk.keyboard = !Desk.keyboard; break;
            case "values": Prefs.overlay = !Prefs.overlay; break;
            case "play": Player.playPause(); break;
            case "next": Player.next(); break;
            case "previous": Player.previous(); break;
            }
        }
        function onPictureTaken(path: string, saved: bool): void {
            if (saved)
                Session.notify(qsTr("Picture saved"), path.replace(/^.*\/([^/]+\/[^/]+)$/, "$1"), false);
            else
                onTop.said(qsTr("The picture could not be saved"), true);
        }
    }
}
