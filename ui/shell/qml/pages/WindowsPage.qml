import QtQuick
import PiDeck

// Programs for Windows, which run with Wine.
Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal openRequested(string id)
    signal folderRequested(string path, string name)
    signal launchRequested(string id)
    signal moreRequested(var program)
    signal kernelRequested
    signal confirmRequested(string title, string text, string action, var callback)
    readonly property var hints: [
        { key: "Enter", label: qsTr("Choose") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: Wine.busy ? qsTr("Wine is preparing its folder …") : ""
    readonly property Item entry: install
    onShownChanged: {
        if (shown) {
            Wine.refresh();
            Programs.refresh();
        }
    }

    readonly property var programs: Programs.list.filter(p => p.id.startsWith("wine-"))
    // Programs for Intel processors expect small pages.
    readonly property bool wrongKernel: (Daemon.machine.page_size ?? 4096) !== 4096

    Panel {
        id: main
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68; bottom: parent.bottom; bottomMargin: 10 }
        Heading { x: 20; y: 16; text: qsTr("Installed Windows programs"); font.pixelSize: 20 }
        DeckText {
            anchors { left: parent.left; right: parent.right; margins: 20; top: parent.top; topMargin: 54 }
            visible: page.programs.length === 0
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            lineHeight: 1.25
            color: Theme.quiet
            text: qsTr("None yet. Open a file that ends in .exe or .msi, for example from the downloads. Installers put their programs into this list, others simply start.") + "\n\n"
                + qsTr("Small and older programs run best. Games with 3D graphics mostly do not, the graphics of the Pi lack what they need. Streaming from a PC works better for those.")
        }
        GridView {
            id: grid
            anchors { fill: parent; leftMargin: 14; rightMargin: 6; topMargin: 56; bottomMargin: 8 }
            visible: page.programs.length > 0
            clip: true
            keyNavigationEnabled: false
            cellWidth: Math.floor(width / 4)
            cellHeight: 132
            model: page.programs
            delegate: Item {
                required property var modelData
                width: grid.cellWidth
                height: grid.cellHeight
                AppTile {
                    anchors { fill: parent; margins: 6 }
                    program: parent.modelData
                    onActivated: page.launchRequested(parent.modelData.id)
                    onHeld: page.moreRequested(parent.modelData)
                }
            }
        }
    }

    Flickable {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin - 6; top: main.top; bottom: main.bottom }
        width: 332
        contentHeight: list.height + 12
        clip: true
        interactive: contentHeight > height
        boundsBehavior: Flickable.StopAtBounds
        Column {
            id: list
            x: 6
            width: 320
            spacing: 8
            Panel {
                width: parent.width
                height: warning.height + 32
                visible: page.wrongKernel || Session.simulated
                Column {
                    id: warning
                    anchors { left: parent.left; right: parent.right; top: parent.top; margins: 16 }
                    spacing: 10
                    Heading { width: parent.width; text: qsTr("Another kernel first"); font.pixelSize: 18 }
                    DeckText {
                        width: parent.width
                        text: qsTr("Windows programs need the kernel with 4K pages. The deck tries it for one start, after that you decide.")
                        color: Theme.quiet
                        font.pixelSize: 14
                        wrapMode: Text.Wrap
                        elide: Text.ElideNone
                    }
                    DeckButton { objectName: "kernel"; width: parent.width; height: 48; primary: true; text: qsTr("Try the 4K kernel"); onClicked: page.kernelRequested() }
                }
            }
            DeckButton { id: install; width: parent.width; height: 52; icon: "folder"; text: qsTr("Choose a file"); onClicked: page.folderRequested(Places.folders.find(f => f.id === "downloads")?.path ?? Places.home, "") }
            DeckButton { width: parent.width; height: 48; icon: "trash"; text: qsTr("Uninstall programs"); enabled: !Wine.busy; onClicked: Wine.show("uninstall") }
            DeckButton { width: parent.width; height: 48; icon: "settings"; text: qsTr("Settings of Wine"); enabled: !Wine.busy; onClicked: Wine.show("settings") }
            DeckButton { width: parent.width; height: 48; icon: "drive"; text: qsTr("Drive C"); enabled: Wine.ready; onClicked: page.folderRequested(Wine.drive, "") }
            DeckButton {
                width: parent.width; height: 48
                icon: "restart"
                text: qsTr("Start all over")
                enabled: Wine.ready && !Wine.busy
                onClicked: page.confirmRequested(qsTr("Remove all Windows programs?"), qsTr("Everything on drive C is lost, also what the programs have saved there."), qsTr("Remove"), () => Wine.reset())
            }
        }
    }
}
