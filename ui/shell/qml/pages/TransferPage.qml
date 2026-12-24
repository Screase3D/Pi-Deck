import QtQuick
import PiDeck

// Files and texts between the deck and a phone.
Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal openRequested(string id)
    // Where going back leads.
    readonly property string above: "files"
    signal folderRequested(string path, string name)
    readonly property var hints: [
        { key: "Enter", label: Exchange.running ? qsTr("End") : qsTr("Start") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property string note: Exchange.running ? qsTr("Only reachable in your own network, ends by itself after 15 minutes without use") : ""
    readonly property Item entry: toggle
    readonly property var placeNames: ({ games: qsTr("Games"), pictures: qsTr("Pictures"), music: qsTr("Music"), videos: qsTr("Videos"), documents: qsTr("Documents"), downloads: qsTr("Downloads") })

    DeckButton {
        id: back
        x: Theme.margin
        y: 10
        width: 48
        padding: 0
        icon: "back"
        Accessible.name: qsTr("To the files")
        onClicked: page.openRequested("files")
    }
    Heading { anchors { left: back.right; leftMargin: 14; verticalCenter: back.verticalCenter } text: qsTr("From phone to deck and back"); font.pixelSize: 24 }

    Panel {
        id: main
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68; bottom: parent.bottom; bottomMargin: 10 }
        Rectangle {
            id: frame
            x: 16; y: 16
            width: 196; height: 196
            radius: 12
            color: Exchange.running ? "white" : Theme.raised
            Behavior on color { ColorAnimation { duration: Theme.normal } }
            Image {
                anchors { fill: parent; margins: 6 }
                source: Exchange.link ? "image://qr/" + encodeURIComponent(Exchange.link) : ""
                // One pixel per module, enlarged without blurring.
                smooth: false
                cache: false
                visible: Exchange.running
                Accessible.role: Accessible.Graphic
                Accessible.name: qsTr("Code for the camera of the phone")
            }
            Glyph { anchors.centerIn: parent; visible: !Exchange.running; name: "phone"; tone: Theme.quiet; size: 76 }
        }
        Column {
            anchors { left: frame.right; leftMargin: 20; right: parent.right; rightMargin: 16; top: frame.top; topMargin: 4 }
            spacing: 10
            Heading {
                width: parent.width
                text: Exchange.running ? Exchange.visited ? qsTr("Connected") : qsTr("Point the camera here") : qsTr("Exchange files")
                font.pixelSize: 24
            }
            DeckText {
                width: parent.width
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                lineHeight: 1.2
                color: Theme.quiet
                text: Exchange.running ? qsTr("Or open this address in any browser in the same network and enter the number:") : qsTr("The phone needs no app, only its camera and the same Wi-Fi. Files, pictures and texts go both ways.")
            }
            Column {
                visible: Exchange.running
                DeckText { text: Exchange.address; font.family: Theme.display; font.weight: Font.Bold; font.pixelSize: 18 }
                DeckText {
                    text: Exchange.pin ? Exchange.pin.slice(0, 3) + " " + Exchange.pin.slice(3) : qsTr("Too many wrong numbers, only the code works now")
                    color: Exchange.pin ? Theme.accent : Theme.errorText
                    font.family: Exchange.pin ? Theme.display : Theme.body
                    font.weight: Font.ExtraBold
                    font.pixelSize: Exchange.pin ? 24 : 15
                }
            }
            DeckButton {
                id: toggle
                objectName: "exchange"
                height: 52
                primary: !Exchange.running
                text: Exchange.running ? qsTr("End") : qsTr("Start")
                onClicked: Exchange.running ? Exchange.stop() : Exchange.start()
            }
        }
        Item {
            id: arriving
            anchors { left: parent.left; right: parent.right; top: frame.bottom; margins: 16; topMargin: 12 }
            height: visible ? 40 : 0
            visible: Exchange.current.name !== undefined
            DeckText { id: arrivingName; width: parent.width - 60; text: Exchange.current.name ?? ""; font.pixelSize: 15; font.weight: Font.DemiBold }
            DeckText { anchors.right: parent.right; text: Fmt.percent(100 * (Exchange.current.done ?? 0) / Math.max(1, Exchange.current.total ?? 1)); font.pixelSize: 15 }
            SlashMeter { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 14; bars: 48; value: (Exchange.current.done ?? 0) / Math.max(1, Exchange.current.total ?? 1); limits: [0, 0, 1.1] }
        }
        ListView {
            id: list
            anchors { left: parent.left; right: parent.right; top: arriving.bottom; bottom: parent.bottom; margins: 10; topMargin: 6 }
            clip: true
            keyNavigationEnabled: false
            interactive: contentHeight > height
            boundsBehavior: Flickable.StopAtBounds
            model: Exchange.received.length
            header: Heading { x: 6; height: list.count > 0 ? 32 : 0; visible: list.count > 0; text: qsTr("Received"); font.pixelSize: 17 }
            delegate: Item {
                id: row
                required property int index
                readonly property var one: Exchange.received[index] ?? ({})
                width: list.width
                height: 44
                activeFocusOnTab: true
                readonly property int focusMargin: -2
                readonly property int radius: 8
                function show(): void { if (one.path) page.folderRequested(one.path.replace(/\/[^/]*$/, ""), one.name); }
                Accessible.role: Accessible.Button
                Accessible.name: one.name ?? ""
                Keys.onReturnPressed: show()
                Rectangle { x: 6; width: parent.width - 12; height: 1; color: Theme.line }
                DeckText { anchors { left: parent.left; leftMargin: 8; right: where.left; rightMargin: 10; verticalCenter: parent.verticalCenter } text: row.one.name ?? ""; font.pixelSize: 15; font.weight: Font.DemiBold }
                DeckText { id: where; anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter } text: (page.placeNames[row.one.place] ?? "") + (row.one.console ? ", " + row.one.console : ""); color: Theme.quiet; font.pixelSize: 14 }
                Tap { onHit: row.show() }
            }
        }
    }

    Column {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: main.top }
        width: 316
        spacing: 8
        SwitchRow {
            width: parent.width
            label: qsTr("Sort what arrives")
            detail: qsTr("By kind, games by console")
            on: !Prefs.transferPlain
            onToggled: Prefs.transferPlain = !Prefs.transferPlain
        }
        Panel {
            width: parent.width
            height: main.height - 70
            Heading { x: 16; y: 12; text: qsTr("For the phone") }
            DeckText {
                anchors { left: parent.left; right: parent.right; margins: 16; top: parent.top; topMargin: 48 }
                visible: Exchange.offers.length === 0
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                lineHeight: 1.2
                color: Theme.quiet
                font.pixelSize: 15
                text: qsTr("Choose files, then “More” and “To the phone”. They show up here and in the browser of the phone.")
            }
            ListView {
                id: offers
                anchors { fill: parent; margins: 10; topMargin: 46; bottomMargin: 74 }
                clip: true
                spacing: 6
                keyNavigationEnabled: false
                interactive: contentHeight > height
                boundsBehavior: Flickable.StopAtBounds
                model: Exchange.offers
                delegate: Rectangle {
                    id: offer
                    required property var modelData
                    width: offers.width
                    height: 46
                    radius: Theme.buttonRadius
                    color: Theme.raised
                    DeckText { anchors { left: parent.left; leftMargin: 12; right: gone.left; verticalCenter: parent.verticalCenter } text: offer.modelData.name; font.pixelSize: 15; font.weight: Font.DemiBold }
                    DeckButton { id: gone; anchors { right: parent.right; verticalCenter: parent.verticalCenter } width: 46; height: 44; padding: 0; icon: "close"; color: "transparent"; border.width: 0; Accessible.name: qsTr("Remove %1").arg(offer.modelData.name); onClicked: Exchange.withdraw(offer.modelData.path) }
                }
            }
            DeckButton {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 14 }
                height: 50
                icon: "folder"
                text: qsTr("Choose files")
                onClicked: page.openRequested("files")
            }
        }
    }
}
