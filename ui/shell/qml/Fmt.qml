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
    // How one would say the time, in three parts. Nobody says seven past.
    function spokenTime(time: date): var {
        const german = Qt.locale().name.startsWith("de");
        const steps = Math.round(time.getMinutes() / 5);
        const hour = time.getHours() + (steps >= (german ? 5 : 7) ? 1 : 0);
        const part = steps % 12;
        const hours = german ? ["zwölf", "eins", "zwei", "drei", "vier", "fünf", "sechs", "sieben", "acht", "neun", "zehn", "elf"]
                             : ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"];
        const name = hours[hour % 12];
        if (german)
            return part === 0 ? ["Es ist", name === "eins" ? "ein" : name, "Uhr"]
                : ["Es ist", ["", "fünf nach", "zehn nach", "Viertel nach", "zwanzig nach", "fünf vor halb", "halb", "fünf nach halb", "zwanzig vor", "Viertel vor", "zehn vor", "fünf vor"][part], name];
        return part === 0 ? ["It is", name, "o’clock"]
            : ["It is", ["", "five past", "ten past", "a quarter past", "twenty past", "twenty-five past", "half past", "twenty-five to", "twenty to", "a quarter to", "ten to", "five to"][part], name];
    }
    function watts(value: var): string { return unit(value, 1, "W"); }
    function volts(value: var): string { return unit(value, 2, "V"); }

    function clock(mhz: var): string {
        return mhz === undefined || mhz === null ? none : unit(mhz / 1000, 1, "GHz");
    }

    // The way disks are sold, in thousands.
    function bytes(size: var): string {
        return size >= 1e9 ? unit(size / 1e9, size < 1e10 ? 1 : 0, "GB") : size >= 1e6 ? unit(size / 1e6, 0, "MB") : size >= 1000 ? unit(size / 1e3, 0, "kB") : unit(size, 0, "B");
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

    // What is left of a timer.
    function countdown(seconds: real): string {
        const all = Math.max(0, Math.round(seconds)), two = n => String(n).padStart(2, "0");
        const h = Math.floor(all / 3600), m = Math.floor(all / 60) % 60;
        return h > 0 ? h + ":" + two(m) + ":" + two(all % 60) : m + ":" + two(all % 60);
    }
    // A time that is still to come: today only the hour, otherwise with the day.
    function soon(time: real): string {
        const then = new Date(time), hour = Qt.formatTime(then, "hh:mm");
        return then.toDateString() === new Date().toDateString() ? hour : Qt.locale().standaloneDayName(then.getDay(), Locale.ShortFormat) + " " + hour;
    }
    // Days of the week from 1 for Monday.
    function days(list: var): string {
        const days = list ?? [];
        const same = other => days.length === other.length && other.every(d => days.includes(d));
        if (days.length === 0)
            return qsTr("Once");
        if (days.length === 7)
            return qsTr("Every day");
        if (same([1, 2, 3, 4, 5]))
            return qsTr("On weekdays");
        if (same([6, 7]))
            return qsTr("On weekends");
        return days.map(d => Qt.locale().standaloneDayName(d % 7, Locale.ShortFormat).slice(0, 2)).join(", ");
    }
    // For the codes of the World Meteorological Organization.
    function weather(code: int): string {
        if (code === 0) return qsTr("Clear");
        if (code === 1) return qsTr("Mostly clear");
        if (code === 2) return qsTr("Partly cloudy");
        if (code <= 3) return qsTr("Overcast");
        if (code <= 48) return qsTr("Fog");
        if (code <= 55) return qsTr("Drizzle");
        if (code === 56 || code === 57 || code === 66 || code === 67) return qsTr("Freezing rain");
        if (code <= 65) return code === 65 ? qsTr("Heavy rain") : qsTr("Rain");
        if (code <= 77) return code === 75 ? qsTr("Heavy snow") : qsTr("Snow");
        if (code <= 82) return qsTr("Showers");
        if (code <= 86) return qsTr("Snow showers");
        return qsTr("Thunderstorm");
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
        case "programs": return qsTr("Programs");
        case "update-check": return qsTr("Daily look for updates");
        case "warn-temp": return qsTr("Heat warning");
        case "assistant": return qsTr("Assistant");
        case "service": return qsTr("Service");
        case "tweak": return qsTr("Optimisation");
        case "hide": return qsTr("Finding");
        case "version": return qsTr("Pi-Deck");
        case "hostname": return qsTr("Name of the deck");
        case "timezone": return qsTr("Time zone");
        case "language": return qsTr("Language of the system");
        case "keyboard": return qsTr("Keyboard of the system");
        case "wifi-country": return qsTr("Country for the Wi-Fi");
        case "ssh": return qsTr("Access over SSH");
        case "session": return qsTr("After switching on");
        case "autologin": return qsTr("Start without a password");
        case "packages": return qsTr("Updates of the system");
        case "share": return qsTr("Shared folder");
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
        case "programs": return value.names.join(", ") + ", " + (value.installed ? qsTr("installed") : qsTr("removed"));
        case "assistant": return level(value);
        case "service": return (value.enabled ? qsTr("%1 starts by itself") : qsTr("%1 no longer starts by itself")).arg(unitName(value.unit));
        case "tweak": return tweak(value.id).label + ", " + (value.on ? qsTr("On") : qsTr("Off"));
        case "hide": return finding({ kind: value.id.split(":")[0], args: { unit: value.id.split(":")[1] ?? "", name: value.id.split(":")[1] ?? "", temp: 0 }, text: value.id }).title + ", " + (value.from ? qsTr("hidden") : qsTr("shown"));
        case "version":
        case "hostname": return value;
        case "timezone": return zone(value);
        case "language": return Regions.languageName(value);
        case "keyboard": return value;
        case "wifi-country": return value ? Regions.countryName(value) : none;
        case "ssh": return value ? qsTr("On") : qsTr("Off");
        case "session": return session(value);
        case "autologin": return value || qsTr("Off");
        case "share": return value.name + " (" + value.host + "), " + (value.connected ? qsTr("connected") : qsTr("removed"));
        case "packages": {
            const count = Object.keys(value).length;
            return count ? qsTr("%n package(s)", "", count) : qsTr("unused ones removed");
        }
        }
        return JSON.stringify(value);
    }

    // Name and explanation of a switch of the system.
    function tweak(id: string): var {
        switch (id) {
        case "wifi-awake": return { icon: "wifi", label: qsTr("Keep the Wi-Fi awake"), detail: qsTr("Streaming and SSH answer quicker, costs a little power") };
        case "game-memory": return { icon: "chip", label: qsTr("More memory for games"), detail: qsTr("What nobody uses moves into compressed memory earlier") };
        case "foreground": return { icon: "game", label: qsTr("Your programs first"), detail: qsTr("Updates and services in the background wait when the processor is busy") };
        case "watchdog": return { icon: "restart", label: qsTr("Restart when the deck hangs"), detail: qsTr("The hardware does it by itself after 15 seconds without a sign of life") };
        case "login-screen": return { icon: "lock", label: qsTr("Login screen of Pi-Deck"), detail: qsTr("Asks for the password after logging out, also for touch") };
        case "boot-logo": return { icon: "bolt", label: qsTr("Start screen of Pi-Deck"), detail: qsTr("From switching on until the interface is there") };
        case "quick-stop": return { icon: "power", label: qsTr("Switch off without waiting"), detail: qsTr("A service that hangs gets 12 seconds and not 90") };
        case "kept-log": return { icon: "list", label: qsTr("Keep messages of the system"), detail: qsTr("They survive a restart and help after a crash, at most 100 MB") };
        case "lean-downloads": return { icon: "archive", label: qsTr("Delete installation files at once"), detail: qsTr("Packages do not stay on the SSD after they are installed") };
        case "quick-installs": return { icon: "bolt", label: qsTr("Install quicker"), detail: qsTr("The index of the manuals is built at night, not after every package") };
        case "no-indexer": return { icon: "search", label: qsTr("Plasma does not index files"), detail: qsTr("Its search in the background costs processor time and space") };
        case "phone-door": return { icon: "phone", label: qsTr("Firewall lets phone and PC in"), detail: qsTr("Opens the ports 8475 and 8476 for exchange and remote access") };
        case "internet-time": return { icon: "timer", label: qsTr("Set the clock from the internet"), detail: qsTr("A Pi has no battery for it, a wrong time disturbs updates and secure pages") };
        case "skip-cloud-init": return { icon: "bolt", label: qsTr("Leave out the cloud setup"), detail: qsTr("Raspberry Pi OS looks for it at every start, a deck needs it only once") };
        }
        return { icon: "tools", label: id, detail: "" };
    }
    // What a service that can be left out is for.
    function service(unit: string): var {
        switch (unitName(unit)) {
        case "NetworkManager-wait-online":
        case "systemd-networkd-wait-online": return { label: qsTr("Wait for the network when starting"), detail: qsTr("Only needed by servers") };
        case "ModemManager": return { label: qsTr("Mobile modems"), detail: qsTr("For sticks with a SIM card, disturbs ESP32 boards") };
        case "cups": return { label: qsTr("Printing"), detail: "cups" };
        case "cups-browsed": return { label: qsTr("Finding printers in the network"), detail: "cups-browsed" };
        case "triggerhappy": return { label: qsTr("Special keys on the console"), detail: qsTr("Pi-Deck takes care of them itself") };
        case "fstrim.timer": return { label: qsTr("Care for the SSD"), detail: qsTr("Once a week it learns what is free, that keeps it quick") };
        case "rpi-eeprom-update": return { label: qsTr("Updates of the bootloader"), detail: qsTr("Installs new firmware of the Pi at the start") };
        case "avahi-daemon": return { label: qsTr("Name in the home network"), detail: qsTr("The deck as name.local, also finds printers and speakers") };
        case "apt-daily.timer": return { label: qsTr("Look for updates every day"), detail: qsTr("Pi-Deck looks when you open the updates") };
        case "apt-daily-upgrade.timer": return { label: qsTr("Install updates every day"), detail: qsTr("Security updates need it, if they are set up") };
        case "unattended-upgrades": return { label: qsTr("Security updates"), detail: qsTr("Lets a running installation finish before switching off") };
        case "man-db.timer": return { label: qsTr("Index of the manuals"), detail: qsTr("Built once a day") };
        case "dpkg-db-backup.timer": return { label: qsTr("Backup of the package list"), detail: qsTr("Once a day, tiny") };
        case "e2scrub_all.timer":
        case "e2scrub_reap": return { label: qsTr("Check of LVM drives"), detail: qsTr("A Pi usually has none") };
        case "motd-news.timer": return { label: qsTr("News on the console"), detail: qsTr("Advertising for whoever signs in") };
        case "rpcbind":
        case "nfs-blkmap": return { label: qsTr("Shared folders with NFS"), detail: qsTr("Not needed for a NAS with Windows sharing") };
        case "smbd":
        case "nmbd":
        case "winbind":
        case "samba-ad-dc": return { label: qsTr("Share folders of the deck"), detail: qsTr("Only if other computers open folders on the deck") };
        case "exim4": return { label: qsTr("Mail server"), detail: qsTr("Hardly anybody needs one on a handheld") };
        case "rsyslog": return { label: qsTr("Second log"), detail: qsTr("systemd already writes everything down") };
        case "glamor-test":
        case "rp1-test": return { label: qsTr("Test of the display for X11"), detail: qsTr("Wayland does not need it") };
        case "power-profiles-daemon": return { label: qsTr("Power profiles of the desktop"), detail: qsTr("Pi-Deck has its own") };
        case "switcheroo-control": return { label: qsTr("Second graphics card"), detail: qsTr("The Pi has only one") };
        case "lvm2-monitor":
        case "mdmonitor": return { label: qsTr("Watch over RAID and LVM"), detail: qsTr("Only for several drives in one") };
        case "pcscd": return { label: qsTr("Smart cards"), detail: qsTr("For card readers and some security keys") };
        case "docker":
        case "containerd": return { label: "Docker", detail: qsTr("Containers start again with it") };
        case "cockpit": return { label: "Cockpit", detail: qsTr("The deck in a browser, port 9090") };
        case "earlyoom": return { label: "EarlyOOM", detail: qsTr("Steps in before the memory is full") };
        case "fail2ban": return { label: "Fail2ban", detail: qsTr("Locks out who guesses passwords") };
        case "prometheus-node-exporter": return { label: "Node Exporter", detail: qsTr("Readings for Prometheus, port 9100") };
        case "smartmontools":
        case "smartd": return { label: "SMART", detail: qsTr("Watches the health of the drives") };
        }
        return null;
    }
    // Why a handheld can do without a program.
    function why(reason: string): var {
        switch (reason) {
        case "office": return { icon: "edit", text: qsTr("Made for a large screen") };
        case "mail": return { icon: "note", text: qsTr("The phone does this better, and it runs in the background") };
        case "games": return { icon: "game", text: qsTr("Came with the desktop") };
        case "learning": return { icon: "code", text: qsTr("For school and first steps") };
        case "paper": return { icon: "file", text: qsTr("Only with a printer or scanner") };
        case "setup": return { icon: "check", text: qsTr("Was only needed to set up the system") };
        case "help": return { icon: "info", text: qsTr("Manuals that are on the internet as well") };
        case "ours": return { icon: "download", text: qsTr("Pi-Deck installs and updates itself") };
        case "double": return { icon: "copy", text: qsTr("There is something better installed for this") };
        case "scripts": return { icon: "keyboard", text: qsTr("For Japanese, Chinese, Hebrew and others") };
        }
        return { icon: "tools", text: "" };
    }

    function zone(name: var): string { return String(name ?? none).replace(/_/g, " "); }
    // What the login screen starts.
    function session(id: var): string {
        return Daemon.host.sessions?.find(s => s.id === id)?.name ?? id ?? none;
    }

    function source(name: string): string {
        switch (name) {
        case "ui": return qsTr("by you");
        case "cli": return qsTr("command line");
        case "ai": return qsTr("assistant");
        }
        return qsTr("system");
    }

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
        return Daemon.apps.find(a => a.id === id)?.name ?? (id.includes(":") ? Store.nameOf(id) : id);
    }

    function unitName(unit: var): string { return String(unit).replace(/\.service$/, ""); }

    // What happens with files right now.
    function transfer(job: var): string {
        if (!job.kind)
            return "";
        const what = job.count > 1 ? qsTr("%n thing(s)", "", job.count) : job.name ?? "";
        const words = { copy: qsTr("Copying %1"), move: qsTr("Moving %1"), trash: qsTr("Throwing away %1"), remove: qsTr("Deleting %1"), restore: qsTr("Putting back %1"), unpack: qsTr("Unpacking %1"), pack: qsTr("Packing %1") };
        const text = (words[job.kind] ?? "").arg(what);
        // A NAS that has gone, or one that is about to.
        if (job.state === "away" || job.speed > 0 && job.speed < 2000)
            return qsTr("Waiting for the other computer");
        return job.speed > 0 ? text + " · " + bytes(job.speed) + "/s · " + remaining(job.rest) : text;
    }
    function remaining(seconds: real): string {
        return seconds < 90 ? qsTr("%1 s left").arg(Math.max(1, Math.round(seconds))) : seconds < 5400 ? qsTr("%1 min left").arg(Math.round(seconds / 60)) : qsTr("%1 h left").arg(Math.round(seconds / 3600));
    }

    // What the assistant asks for, or what helps against a trouble.
    function request(request: var): string {
        switch (request.do) {
        case "set":
            if (request.setting.key === "service")
                return settingValue(request.setting);
            return settingName(request.setting.key) + ": " + settingValue(request.setting);
        case "try-boot": return qsTr("Trial start with %1").arg(boot(request.config));
        case "install": return qsTr("Install %1").arg(appName(request.id));
        case "remove": return qsTr("Remove %1").arg(appName(request.id));
        case "uninstall": return qsTr("Remove %1").arg(request.ids.map(id => Daemon.programs.find(p => p.id === id)?.name ?? id.replace(/^\w+:/, "")).join(", "));
        case "add-parts": return qsTr("Install the missing packages");
        case "undo": return qsTr("Take back change %1").arg(request.entry);
        case "restart": return qsTr("Start %1 again").arg(unitName(request.unit));
        case "upgrade": return qsTr("Update the system");
        case "repair": return qsTr("Repair the packages");
        case "clean": return request.what === "orphans" ? qsTr("Remove unused packages") : request.what === "log" ? qsTr("Delete old system messages") : request.what === "settings" ? qsTr("Delete settings of removed packages") : qsTr("Delete installation files");
        case "stress-test": return qsTr("Stress test for %1 min").arg(Math.round(request.seconds / 60));
        }
        return JSON.stringify(request);
    }

    // What the self test looks at.
    function check(id: string): string {
        switch (id) {
        case "software": return qsTr("Version and system");
        case "parts": return qsTr("Extra packages");
        case "sensors": return qsTr("Readings");
        case "power": return qsTr("Power");
        case "fan": return qsTr("Fan");
        case "undo": return qsTr("Change and undo");
        case "trial": return qsTr("Trial start");
        case "watchdog": return qsTr("Watchdog");
        case "ssd": return qsTr("SSD");
        case "disk": return qsTr("Write and read");
        case "switches": return qsTr("Switches");
        case "secrets": return qsTr("Passwords");
        case "services": return qsTr("Services");
        case "packages": return qsTr("Packages");
        case "time": return qsTr("Time");
        case "online": return qsTr("Internet and updates");
        case "shares": return qsTr("Shared folders");
        case "health": return qsTr("Findings");
        case "session": return qsTr("Session and screen");
        case "graphics": return qsTr("Graphics");
        case "load": return qsTr("Own consumption");
        case "wifi": return qsTr("Wi-Fi");
        case "bluetooth": return qsTr("Bluetooth");
        case "exchange": return qsTr("Reachable for the phone");
        case "gamepad": return qsTr("Touch buttons");
        case "picture": return qsTr("Screenshot");
        case "backup": return qsTr("Backup");
        case "emulators": return qsTr("Emulators");
        case "claude": return qsTr("Claude Code");
        case "edges": return qsTr("Edges of the picture");
        case "touch": return qsTr("Touch");
        case "keys": return qsTr("Keyboard");
        case "sound": return qsTr("Sound");
        case "camera": return qsTr("Camera");
        }
        return id;
    }
    // One sentence for what is not as it should be.
    function checkReason(id: string, reason: string): string {
        switch (reason) {
        case "": return "";
        case "left-out": return qsTr("You left this out.");
        case "desktop": return qsTr("Only in the session of Pi-Deck.");
        }
        switch (id + "/" + reason) {
        case "software/old-service": return qsTr("Another version runs than the installed one, restart the deck.");
        case "software/other-system": return qsTr("Made for Debian 13.");
        case "parts/missing": return qsTr("Missing, see Findings:");
        case "sensors/stands-still": return qsTr("The readings do not change.");
        case "sensors/no-temperature": return qsTr("No sensible temperature.");
        case "sensors/no-readings": return qsTr("Clock or memory is missing.");
        case "sensors/no-gpu": return qsTr("The load of the GPU is missing.");
        case "power/no-sensor": return qsTr("The power chip does not answer.");
        case "power/implausible": return qsTr("These values cannot be right.");
        case "power/no-throttle": return qsTr("The firmware does not tell whether it slows down.");
        case "power/low-voltage": return qsTr("The voltage was too low since the start.");
        case "fan/no-fan": return qsTr("No fan on the connector.");
        case "fan/not-followed": return qsTr("The fan does not take the speed.");
        case "fan/does-not-turn":
        case "fan/seen": return qsTr("Driven, but it does not turn. Check the plug.");
        case "undo/no-clock": return qsTr("The clock cannot be controlled here.");
        case "undo/not-followed": return qsTr("The processor does not follow the profile.");
        case "undo/not-undone": return qsTr("The way back did not work.");
        case "undo/damaged": return qsTr("The history is damaged.");
        case "trial/no-config": return qsTr("No config.txt was found.");
        case "trial/never": return qsTr("Never used so far, see Tuning, Clock.");
        case "watchdog/none": return qsTr("Not found.");
        case "watchdog/off": return qsTr("Off, see Tuning, Optimise.");
        case "ssd/no-ssd": return qsTr("None found.");
        case "ssd/no-readings": return qsTr("Does not tell everything.");
        case "ssd/hot": return qsTr("Gets hot.");
        case "disk/damaged": return qsTr("Something else came back than was written!");
        case "disk/full": return qsTr("Nearly full.");
        case "disk/slow": return qsTr("Writes slowly.");
        case "disk/read-only": return qsTr("Cannot be written to.");
        case "switches/closed": return qsTr("The service cannot write there:");
        case "secrets/missing": return qsTr("The folder is missing:");
        case "secrets/open": return qsTr("Others can read them!");
        case "services/failed": return qsTr("Failed:");
        case "packages/broken": return qsTr("Something does not fit together:");
        case "time/not-set": return qsTr("Not set from the internet.");
        case "online/busy": return qsTr("An update is being worked on.");
        case "online/offline": return qsTr("GitHub cannot be reached.");
        case "online/update": return qsTr("There is a newer version:");
        case "shares/none": return qsTr("None set up.");
        case "shares/away": return qsTr("Not all of them answer.");
        case "health/findings": return qsTr("See the page next to this one:");
        case "health/damaged": return qsTr("The check did not work.");
        case "session/no-helper": return qsTr("The helper of the session does not answer.");
        case "graphics/software": return qsTr("The processor draws, not the GPU.");
        case "graphics/slow": return qsTr("Not smooth.");
        case "load/heavy": return qsTr("Needs more than it should.");
        case "wifi/weak": return qsTr("Weak.");
        case "wifi/offline": return qsTr("No connection.");
        case "bluetooth/missing": return qsTr("No adapter found.");
        case "bluetooth/off": return qsTr("Switched off.");
        case "exchange/firewall": return qsTr("The firewall blocks it, see Files, Phone.");
        case "exchange/tunnel": return qsTr("A tunnel carries off the answers:");
        case "exchange/offline": return qsTr("No network.");
        case "gamepad/missing": return qsTr("The controller did not appear.");
        case "gamepad/no-rights": return qsTr("No right to make a controller, log in again.");
        case "picture/missing": return qsTr("Did not work.");
        case "backup/never": return qsTr("None yet, see Settings, Backup.");
        case "backup/old": return qsTr("Older than a week.");
        case "emulators/none": return qsTr("None installed.");
        case "claude/missing": return qsTr("Not installed.");
        case "claude/signed-out": return qsTr("Not signed in.");
        case "edges/seen": return qsTr("The screen cuts something off or scales the picture.");
        case "touch/missing": return qsTr("No touchscreen found.");
        case "touch/off-target": return qsTr("Touches land beside the finger.");
        case "touch/one-finger": return qsTr("Only one finger at a time.");
        case "sound/missing": return qsTr("No program to play it.");
        case "sound/silent": return qsTr("Playing did not work.");
        case "sound/seen": return qsTr("Nothing to be heard, check the output in the quick menu.");
        case "camera/missing": return qsTr("The programs are missing.");
        case "camera/none": return qsTr("None found.");
        case "camera/broken": return qsTr("Taking a photo did not work.");
        case "camera/red":
        case "camera/dark": return qsTr("Only one colour in the picture, check the flat cable.");
        case "camera/seen": return qsTr("The picture is not right.");
        }
        return reason;
    }

    // Title and explanation of a trouble the health check has found.
    function finding(finding: var): var {
        const a = finding.args ?? {};
        switch (finding.kind) {
        case "under-voltage": return { title: a.now ? qsTr("The voltage is too low") : qsTr("The voltage was too low"),
            detail: qsTr("Try a shorter cable or a stronger supply for the PD module.") };
        case "usb-current": return { title: qsTr("A USB device draws too much current"), detail: qsTr("Unplug one after the other to find it.") };
        case "heat": return { title: a.slowed ? qsTr("Too hot, the Pi slowed down") : qsTr("The deck gets hot"),
            detail: qsTr("%1 in the last day.").arg(temperature(a.temp)) + " " + (a.cool ? qsTr("The fan already does what it can.") : qsTr("A cooler fan curve helps.")) };
        case "no-fan": return { title: qsTr("No fan found"), detail: qsTr("Is it plugged into the fan connector of the Pi?") };
        case "fan-stuck": return { title: qsTr("The fan does not turn"), detail: qsTr("It should run at %1.").arg(percent(a.percent)) };
        case "disk-full": return { title: qsTr("The storage is nearly full"), detail: qsTr("%1 left.").arg(unit(a.free, 0, "GB")) };
        case "ssd-errors": return { title: qsTr("The SSD reports errors"),
            detail: a.gen3 ? qsTr("Often PCIe Gen 3 is too fast for the cable.") : qsTr("Check the flat cable and back up your data.") };
        case "card-errors": return { title: qsTr("The SD card reports errors"), detail: qsTr("Back up your data soon.") };
        case "ssd-hot": return { title: qsTr("The SSD gets hot"), detail: temperature(a.temp) };
        case "unit-failed": return { title: qsTr("%1 has failed").arg(unitName(a.unit)), detail: a.description ?? "" };
        case "memory-full": return { title: qsTr("The memory is nearly full"), detail: qsTr("Processes shows what needs the most.") };
        case "out-of-memory": return { title: qsTr("The memory was full"), detail: qsTr("The system had to end %1.").arg(a.name) };
        case "slow-start": return { title: qsTr("The start takes longer than needed"), detail: qsTr("%1 costs %2 s and is not needed.").arg(unitName(a.unit)).arg(a.seconds) };
        case "packages-broken": return { title: qsTr("An installation was cut off"), detail: qsTr("Until it is repaired, nothing can be installed, removed or updated: %1").arg(a.names) };
        case "address-conflict": return { title: qsTr("Another device has the same address"), detail: qsTr("%1 also belongs to the device with the MAC %2, so SSH and remote access hardly reach the deck. Reserve another address for the deck in the router and connect it again.").arg(a.name).arg(a.other) };
        case "parts-missing": return { title: qsTr("Pi-Deck could do more"), detail: qsTr("These packages are missing: %1").arg(a.names) };
        case "halt-draw": return { title: qsTr("Switched off, the deck still draws power"), detail: qsTr("About a watt. Tuning, Optimise shows how the bootloader cuts it.") };
        case "time-unsynced": return { title: qsTr("The time is not set"), detail: a.asks === false ? qsTr("Nothing here asks the internet for it.") : qsTr("It comes from the internet. Is the deck online?") };
        }
        return { title: finding.text, detail: "" };
    }

    function level(name: var): string {
        switch (name) {
        case "off": return qsTr("Off");
        case "read": return qsTr("Only look");
        case "ask": return qsTr("Ask first");
        case "auto": return qsTr("Fix small things");
        }
        return none;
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
