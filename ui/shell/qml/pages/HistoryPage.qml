import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    readonly property var hints: [
        { key: "Enter", label: qsTr("Undo") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: qsTr("Nearly every change can be undone")

    // Takes over what is new or different, so that the list can move instead
    // of being built again.
    function sync(): void {
        const wanted = Daemon.journal;
        for (let i = 0; i < wanted.length; ++i) {
            const text = JSON.stringify(wanted[i]);
            if (i < entries.count && entries.get(i).entry === wanted[i].id) {
                if (entries.get(i).text !== text)
                    entries.setProperty(i, "text", text);
            } else if (i < entries.count && entries.get(i).entry > wanted[i].id) {
                entries.remove(i);
                --i;
            } else {
                entries.insert(i, { entry: wanted[i].id, text: text });
            }
        }
        if (entries.count > wanted.length)
            entries.remove(wanted.length, entries.count - wanted.length);
    }
    ListModel { id: entries }
    Connections {
        target: Daemon
        function onJournalChanged(): void { page.sync(); }
    }
    Component.onCompleted: sync()
    signal confirmRequested(string title, string text, string action, var callback)

    Panel {
        anchors { left: parent.left; right: parent.right; margins: Theme.margin; top: parent.top; topMargin: 68 }
        height: 422

        ListView {
            id: list
            anchors { fill: parent; topMargin: 1; bottomMargin: 1 }
            clip: true
            // The arrow keys belong to the navigator.
            keyNavigationEnabled: false
            cacheBuffer: 2000
            model: entries
            add: Transition {
                NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.slow }
                NumberAnimation { property: "x"; from: -40; to: 0; duration: Theme.slow; easing.type: Easing.OutCubic }
            }
            displaced: Transition {
                NumberAnimation { properties: "x,y"; duration: Theme.slow; easing.type: Easing.OutCubic }
                NumberAnimation { property: "opacity"; to: 1; duration: Theme.normal }
            }
            delegate: Item {
                id: entry
                required property string text
                required property int index
                readonly property var modelData: JSON.parse(text)
                // Older versions of packages are usually no longer on offer.
                readonly property bool forGood: modelData.after.key === "packages"
                // Their value says what they are about, once is enough.
                readonly property bool whole: forGood || ["programs", "service", "tweak", "hide", "share"].includes(modelData.after.key)
                readonly property bool active: modelData.status === "applied" && !modelData.undone_by && !forGood
                width: list.width
                height: 82

                Rectangle {
                    visible: entry.index > 0
                    x: 16
                    width: parent.width - 32
                    height: 1
                    color: Theme.line
                }
                DeckText {
                    x: 16
                    width: 110
                    anchors.verticalCenter: parent.verticalCenter
                    text: Fmt.moment(entry.modelData.time)
                    color: Theme.quiet
                    font.family: Theme.display
                    font.pixelSize: 15
                }
                Column {
                    anchors { left: parent.left; leftMargin: 132; right: origin.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
                    spacing: 4
                    DeckText {
                        width: parent.width
                        text: entry.modelData.after.key === "app" ? Fmt.appName(entry.modelData.after.value.id)
                                                                    : Fmt.settingName(entry.modelData.after.key)
                        font.pixelSize: 17
                        font.weight: Font.DemiBold
                    }
                    DeckText {
                        width: parent.width
                        text: (entry.whole ? Fmt.settingValue(entry.modelData.after) : qsTr("%1 to %2").arg(Fmt.settingValue(entry.modelData.before)).arg(Fmt.settingValue(entry.modelData.after)))
                              + (entry.modelData.undo_of ? qsTr(", undone") : "")
                        color: Theme.quiet
                    }
                }
                DeckText {
                    id: origin
                    anchors { right: undo.left; rightMargin: 24; verticalCenter: parent.verticalCenter }
                    text: Fmt.source(entry.modelData.source)
                    color: Theme.quiet
                    font.pixelSize: 15
                }
                Item {
                    id: undo
                    anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
                    width: 142
                    height: Theme.touch
                    DeckButton {
                        anchors.fill: parent
                        visible: entry.active
                        enabled: Daemon.connected
                        text: qsTr("Undo")
                        onClicked: {
                            const change = entry.modelData;
                            if (change.after.key === "boot" && Fmt.settingValue(change.before) !== Fmt.boot({}))
                                page.confirmRequested(qsTr("Back to %1?").arg(Fmt.settingValue(change.before)),
                                    qsTr("The deck restarts once with these settings. After that you decide whether they stay."),
                                    qsTr("Trial start"), () => Daemon.undo(change.id));
                            else if (change.after.key === "version")
                                page.confirmRequested(qsTr("Back to Pi-Deck %1?").arg(change.before.value),
                                    qsTr("The previous version is downloaded and installed. Your settings stay."),
                                    qsTr("Go back"), () => Daemon.undo(change.id));
                            else
                                Daemon.undo(change.id);
                        }
                    }
                    DeckText {
                        anchors.centerIn: parent
                        visible: !entry.active
                        text: {
                            switch (entry.modelData.status) {
                            case "applied": return entry.forGood ? qsTr("Done") : qsTr("Taken back");
                            case "pending": return qsTr("Running …");
                            case "interrupted": return qsTr("Interrupted");
                            }
                            return qsTr("Failed");
                        }
                        color: entry.modelData.status === "failed" ? Theme.errorText : Theme.quiet
                        font.pixelSize: 15
                    }
                }
            }
        }
        DeckText {
            anchors.centerIn: parent
            visible: list.count === 0
            text: Daemon.connected ? qsTr("Nothing was changed yet.") : qsTr("The system service does not answer.")
            color: Theme.quiet
        }
    }
}
