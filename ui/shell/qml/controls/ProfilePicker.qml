import QtQuick
import PiDeck

Segmented {
    stretch: true
    options: ["quiet", "balanced", "turbo"].map(name => ({ value: name, label: Fmt.profile(name) }))
    current: Daemon.settings.config?.profile
    enabled: Daemon.connected && (Daemon.machine.has_clock_control ?? true)
    onPicked: value => Daemon.change("profile", value)
}
