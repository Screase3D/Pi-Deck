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
    SwitchRow {
        width: parent.width
        visible: Desk.alone
        label: qsTr("Open sticks and cards by themselves")
        detail: qsTr("As soon as they are plugged in")
        on: Prefs.mountDrives
        onToggled: Prefs.mountDrives = !on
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
