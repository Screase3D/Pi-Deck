import QtQuick
import PiDeck

Column {
    id: programs

    required property var owner
    readonly property var kinds: ({
        web: qsTr("Web pages"), folder: qsTr("Folders"), text: qsTr("Text and code"), picture: qsTr("Pictures"),
        video: qsTr("Videos"), music: qsTr("Music"), pdf: qsTr("PDF")
    })
    function nameOf(id: string): string { return Programs.list.find(p => p.id === id)?.name ?? id; }

    spacing: 8
    Heading { text: qsTr("What opens what"); height: 30 }
    Repeater {
        model: Programs.openers
        ActionRow {
            required property var modelData
            width: programs.width
            height: 52
            label: programs.kinds[modelData.kind]
            value: modelData.chosen ? programs.nameOf(modelData.chosen) : qsTr("no program for it")
            visible: modelData.options.length > 0
            onRequested: {
                const ids = modelData.options, kind = modelData.kind, names = ids.map(id => programs.nameOf(id));
                programs.owner.pickRequested(label, names, value, name => Programs.choose(kind, ids[names.indexOf(name)]));
            }
        }
    }
    ChoiceRow {
        width: parent.width
        label: qsTr("Searching the web")
        options: [
            { value: "duckduckgo", label: "DuckDuckGo" },
            { value: "startpage", label: "Startpage" },
            { value: "google", label: "Google" },
            { value: "wikipedia", label: "Wikipedia" }
        ]
        current: Prefs.webSearch
        onPicked: value => Prefs.webSearch = value
    }
    Heading { text: qsTr("Projects"); height: 30 }
    ActionRow {
        width: parent.width
        height: 62
        label: qsTr("Where projects are")
        value: Prefs.projectFolders.length === 0 ? qsTr("the usual places") : Prefs.projectFolders.join(", ")
        onRequested: programs.owner.inputRequested({
            title: qsTr("Where projects are"), text: qsTr("One or more folders, separated by commas. A single hyphen brings back the usual places."),
            action: qsTr("Save"), value: Prefs.projectFolders.join(", "), placeholder: Places.home + "/Projects"
        }, text => Prefs.projectFolders = text.trim() === "-" ? [] : text.split(",").map(t => t.trim().replace(/^~/, Places.home).replace(/\/+$/, "")).filter(t => t.startsWith("/")))
    }
    ChoiceRow {
        width: parent.width
        label: qsTr("Serial monitor")
        detail: qsTr("Bits per second")
        options: [9600, 74880, 115200, 460800, 921600].map(n => ({ value: n, label: String(n) }))
        current: Prefs.serialSpeed
        onPicked: value => Prefs.serialSpeed = value
    }
    SwitchRow {
        width: parent.width
        visible: Desk.alone
        label: qsTr("Open sticks and cards by themselves")
        detail: qsTr("As soon as they are plugged in")
        on: Prefs.mountDrives
        onToggled: Prefs.mountDrives = !on
    }
    Heading { visible: Desk.alone; text: qsTr("After switching on"); height: 30 }
    SwitchRow {
        width: parent.width
        visible: Desk.alone
        label: qsTr("Open what was open")
        detail: qsTr("The programs of the last time, in their workspaces. No games")
        on: Prefs.reopen
        onToggled: Prefs.reopen = !on
    }
    Heading { visible: Desk.alone; text: qsTr("Start together with Pi-Deck"); height: 30 }
    Repeater {
        model: Desk.alone ? Prefs.companions : []
        ActionRow {
            required property string modelData
            width: programs.width
            height: 52
            label: programs.nameOf(modelData)
            action: qsTr("Remove")
            onRequested: Prefs.companions = Prefs.companions.filter(id => id !== modelData)
        }
    }
    DeckButton {
        visible: Desk.alone
        height: 52
        icon: "plus"
        text: qsTr("Add a program")
        onClicked: {
            const free = Programs.list.filter(p => !Prefs.companions.includes(p.id)), names = free.map(p => p.name);
            programs.owner.pickRequested(qsTr("Start together with Pi-Deck"), names, "",
                name => Prefs.companions = Prefs.companions.concat([free[names.indexOf(name)].id]));
        }
    }
}
