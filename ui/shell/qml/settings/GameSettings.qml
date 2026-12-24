import QtQuick
import PiDeck

Column {
    id: games

    required property var owner
    function addFolder(): void {
        const taken = f => Prefs.gameFolders.includes(f);
        const entries = Daemon.shares.filter(s => !taken(s.path)).map(s => ({ id: s.path, icon: "server", label: s.name, detail: s.host }))
            .concat(Drives.list.filter(d => d.path && !taken(d.path)).map(d => ({ id: d.path, icon: "usb", label: d.name, detail: Fmt.bytes(d.size) })), [{ id: "", icon: "folder", label: qsTr("Choose a folder in the files"), detail: qsTr("Open it, then “More” and “Look for games in here”") }]);
        owner.menuRequested(qsTr("Where else are games?"), qsTr("In folders named after their console, such as PSP or GBA."), entries, path => path === "" ? owner.openRequested("files") : Prefs.gameFolders = Prefs.gameFolders.concat([path]), null);
    }

    spacing: 8
    Component.onCompleted: Emulators.refresh()

    ChoiceRow {
        width: parent.width
        label: qsTr("Profile for games")
        detail: qsTr("Afterwards everything is as before. Each game can have its own.")
        options: [
            { value: "keep", label: qsTr("as it is") }, { value: "quiet", label: Fmt.profile("quiet") },
            { value: "balanced", label: Fmt.profile("balanced") }, { value: "turbo", label: Fmt.profile("turbo") }
        ]
        current: Prefs.gameProfile
        onPicked: value => Prefs.gameProfile = value
    }
    SwitchRow {
        width: parent.width
        visible: Desk.alone || Session.simulated
        label: qsTr("Pause when you leave")
        detail: qsTr("A game stands still while something else is in front, and takes no power. Streaming goes on.")
        on: Prefs.pauseGames
        onToggled: Prefs.pauseGames = !Prefs.pauseGames
    }
    ActionRow {
        width: parent.width
        label: qsTr("Folders with games")
        detail: Games.home.replace(Places.home, "~")
        action: qsTr("Add")
        onRequested: games.addFolder()
    }
    Repeater {
        model: Prefs.gameFolders.length
        ActionRow {
            required property int index
            readonly property string folder: Prefs.gameFolders[index] ?? ""
            width: games.width
            label: folder.split("/").pop()
            detail: folder
            action: qsTr("Remove")
            onRequested: Prefs.gameFolders = Prefs.gameFolders.filter(f => f !== folder)
        }
    }
    SwitchRow {
        width: parent.width
        label: qsTr("Covers from the network")
        detail: Covers.busy ? qsTr("Searching …") : Prefs.covers ? qsTr("%1 games have one, %2 do not").arg(Covers.there).arg(Covers.missing) : qsTr("From libretro.com, as in RetroArch. The server learns the names of your games.")
        on: Prefs.covers
        onToggled: Prefs.covers = !Prefs.covers
    }
    Heading { topPadding: 10; text: qsTr("Emulators"); font.pixelSize: 18 }
    Repeater {
        model: Emulators.list.length
        SwitchRow {
            required property int index
            readonly property var emulator: Emulators.list[index] ?? ({})
            width: games.width
            enabled: emulator.state !== "new"
            label: qsTr("Fit %1 to the deck").arg(emulator.name ?? "")
            detail: emulator.state === "new" ? qsTr("Start it once, then its settings are there")
                : emulator.id === "ppsspp" ? qsTr("Twice the resolution of a PSP, as this screen can show, instead of three times")
                : qsTr("Goes on where you left, saves every 30 seconds, Start and Select together open the menu")
            on: emulator.state === "fitted"
            onToggled: Emulators.fit(emulator.id, !on)
        }
    }
    DeckText {
        width: parent.width
        wrapMode: Text.Wrap
        elide: Text.ElideNone
        color: Theme.quiet
        font.pixelSize: 14
        text: Emulators.list.length > 0 ? qsTr("Switched off, your own settings come back.") : qsTr("PPSSPP and RetroArch are in the catalogue.")
    }
}
