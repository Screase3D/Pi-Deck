pragma Singleton
import QtQuick
import PiDeck

// Turns readings and settings into text.
QtObject {
    id: root
    readonly property string none: "–"

    function number(value: var, digits: int): string {
        return value === undefined || value === null || isNaN(value)
            ? none : Number(value).toLocaleString(Qt.locale(), "f", digits);
    }

    function unit(value: var, digits: int, name: string): string {
        const text = number(value, digits);
        return text === none ? none : text + " " + name;
    }

    function percent(value: var): string { return unit(value, 0, "%"); }
    function temperature(value: var): string { return unit(value, 0, "°C"); }
    function watts(value: var): string { return unit(value, 1, "W"); }
    function volts(value: var): string { return unit(value, 2, "V"); }

    function clock(mhz: var): string {
        return mhz === undefined || mhz === null ? none : unit(mhz / 1000, 1, "GHz");
    }

    function gigabytes(megabytes: var): string {
        return megabytes === undefined || megabytes === null ? none : unit(megabytes / 1024, 1, "GB");
    }

    function duration(seconds: var): string {
        if (seconds === undefined || seconds === null || !isFinite(seconds))
            return none;
        const minutes = Math.floor(seconds / 60);
        const hours = Math.floor(minutes / 60);
        if (hours >= 48)
            return qsTr("%1 days").arg(Math.floor(hours / 24));
        return hours > 0 ? qsTr("%1 h %2 min").arg(hours).arg(minutes % 60) : qsTr("%1 min").arg(minutes);
    }

    // Short label for a point in time: today the hour, then the day.
    function moment(time: var): string {
        if (!time)
            return none;
        const then = new Date(Number(time));
        const midnight = new Date();
        midnight.setHours(0, 0, 0, 0);
        const days = Math.ceil((midnight - then) / 86400000);
        if (days <= 0)
            return Qt.formatTime(then, "hh:mm");
        if (days === 1)
            return qsTr("yesterday");
        return days < 7 ? Qt.locale().dayName(then.getDay(), Locale.LongFormat)
                        : then.toLocaleDateString(Qt.locale(), Locale.ShortFormat);
    }

    function profile(name: var): string {
        switch (name) {
        case "quiet": return qsTr("Quiet");
        case "balanced": return qsTr("Balance");
        case "turbo": return qsTr("Turbo");
        }
        return none;
    }

    // Settings of config.txt in a few words.
    function boot(config: var): string {
        if (!config)
            return none;
        const parts = [];
        if (config["arm-mhz"])
            parts.push(unit(config["arm-mhz"] / 1000, config["arm-mhz"] % 100 ? 2 : 1, "GHz"));
        if (config["voltage-mv"])
            parts.push("+" + config["voltage-mv"] + " mV");
        if (config["gpu-mhz"])
            parts.push(qsTr("GPU %1 MHz").arg(config["gpu-mhz"]));
        if (config["pcie-gen3"])
            parts.push("PCIe Gen 3");
        if (config["usb-full-current"])
            parts.push(qsTr("USB with full current"));
        if (config["small-pages"])
            parts.push(qsTr("4K kernel"));
        return parts.length ? parts.join(", ") : qsTr("Regular settings");
    }

    function verdict(name: var): string {
        switch (name) {
        case "passed": return qsTr("passed");
        case "errors": return qsTr("wrong results");
        case "crashed": return qsTr("crash");
        case "too-hot": return qsTr("too hot");
        case "low-voltage": return qsTr("voltage too low");
        case "cancelled": return qsTr("stopped");
        }
        return none;
    }

    function sameCurve(a: var, b: var): bool {
        return !!a && !!b && a.hysteresis === b.hysteresis && (a.off_below ?? null) === (b.off_below ?? null)
            && a.points.length === b.points.length
            && a.points.every((p, i) => p.temp === b.points[i].temp && p.speed === b.points[i].speed);
    }

    // Name of a curve if it is one of the templates.
    function curve(curve: var): string {
        const presets = Daemon.settings.presets ?? {};
        if (sameCurve(curve, presets.quiet))
            return qsTr("Quiet");
        if (sameCurve(curve, presets.normal))
            return qsTr("Normal");
        if (sameCurve(curve, presets.cool))
            return qsTr("Cool");
        return qsTr("Own curve");
    }

    function settingName(key: string): string {
        switch (key) {
        case "profile": return qsTr("Profile");
        case "fan": return qsTr("Fan curve");
        case "base-watts": return qsTr("Estimate for display, USB and SSD");
        case "update-channel": return qsTr("Updates");
        case "boot": return qsTr("Clock");
        case "app": return qsTr("Program");
        case "update-check": return qsTr("Daily look for updates");
        case "warn-temp": return qsTr("Heat warning");
        case "version": return qsTr("Pi-Deck");
        }
        return key;
    }

    function settingValue(setting: var): string {
        const value = setting.value;
        switch (setting.key) {
        case "profile": return profile(value);
        case "fan":
            if (value.mode === "custom")
                return curve(value.curve);
            return value.mode === "firmware" ? qsTr("Kernel") : qsTr("curve of the profile");
        case "base-watts": return watts(value);
        case "update-channel": return value === "beta" ? qsTr("previews too") : qsTr("finished versions");
        case "boot": return boot(value);
        case "update-check": return value ? qsTr("On") : qsTr("Off");
        case "warn-temp": return value ? temperature(value) : qsTr("Off");
        case "app": return value.installed ? qsTr("installed") : qsTr("not installed");
        case "version": return value;
        }
        return JSON.stringify(value);
    }

    function source(name: string): string {
        switch (name) {
        case "ui": return qsTr("by you");
        case "cli": return qsTr("command line");
        case "ai": return qsTr("assistant");
        }
        return qsTr("system");
    }

    // What a failed request means for the user.
    function alert(kind: string, temperature: var): string {
        const heat = temperature === undefined || temperature === null ? "" : ", " + root.temperature(temperature);
        switch (kind) {
        case "hot": return qsTr("The deck is hot") + heat;
        case "under-voltage": return qsTr("The voltage is too low");
        case "throttled": return qsTr("The Pi slows down") + heat;
        }
        return kind;
    }

    function appName(id: string): string {
        return Daemon.apps.find(a => a.id === id)?.name ?? id;
    }

    function failure(kind: string, message: string): string {
        switch (kind) {
        case "NotAuthorized":
        case "AccessDenied":
            return qsTr("Not allowed without signing in.");
        case "ServiceUnknown":
        case "NoReply":
        case "Disconnected":
            return qsTr("The system service does not answer.");
        case "Busy":
            return qsTr("Another action is still running.");
        }
        return message;
    }

    function updateFault(fault: var): string {
        switch (fault.kind) {
        case "offline": return qsTr("GitHub cannot be reached. Is the Wi-Fi connected?");
        case "no-access": return qsTr("The repository is private and there is no valid token on the deck. The readme explains how to store one.");
        case "bad-package": return qsTr("The package is damaged and was not installed.") + "\n\n" + fault.message;
        case "not-available": return qsTr("There is no package for this version.");
        }
        return qsTr("The update did not work.") + "\n\n" + fault.message;
    }
}
