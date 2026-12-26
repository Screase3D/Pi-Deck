import QtQuick
import PiDeck

// The last picture of the screen: cut something out, draw on it, make names
// unreadable. Being done puts it into the clipboard and leads back.
Item {
    id: box

    property bool shown: false
    // The window the user came from, 0 without one.
    property int origin: 0
    property string path
    // The original is a photo of the user and stays as it is.
    property bool beside: false
    readonly property var inks: ["#F2553D", "#F2B33D", "#4FB286", "#4C9BE8", "#FFFFFF", "#141413"]
    readonly property var tools: [
        { id: "cut", icon: "crop", label: qsTr("Cut out") }, { id: "pen", icon: "edit", label: qsTr("Pen") },
        { id: "marker", icon: "marker", label: qsTr("Marker") }, { id: "hide", icon: "grid", label: qsTr("Hide") }
    ]
    signal closed
    signal told(string text, bool bad)
    signal sent(string path)

    function open(picture: string, window: int, copy = false): void {
        origin = window;
        beside = copy;
        path = picture;
        sketch.source = "";
        sketch.source = picture;
        sketch.tool = "cut";
        shown = true;
        opacity = 1;
        done.forceActiveFocus();
    }
    function finish(back: bool): void {
        shown = false;
        opacity = 0;
        const window = origin;
        origin = 0;
        closed();
        if (back && window)
            Desk.activate(window);
    }
    function close(): void {
        if (shown)
            finish(true);
    }
    property string next
    function keep(then: string): void {
        next = then;
        if (beside && sketch.steps === 0 && then === "copy") {
            close();
            return;
        }
        sketch.save(beside && sketch.steps > 0);
    }

    Keys.onPressed: event => {
        if (event.matches(StandardKey.Undo))
            sketch.undo();
        else if (event.matches(StandardKey.Copy))
            box.keep("copy");
        else if (event.key >= Qt.Key_1 && event.key <= Qt.Key_4)
            sketch.tool = tools[event.key - Qt.Key_1].id;
        else
            return;
        event.accepted = true;
    }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }
    onVisibleChanged: if (!visible) sketch.source = ""

    Rectangle { anchors.fill: parent; color: Theme.ground }
    MouseArea { anchors.fill: parent }

    Sketch {
        id: sketch
        objectName: "sketch"
        anchors { left: parent.left; top: parent.top; bottom: parent.bottom; right: side.left; margins: Theme.margin }
        // Tones that can be told from any ground.
        ink: box.inks[0]
        onFailed: {
            box.told(qsTr("The picture cannot be read"), true);
            box.finish(true);
        }
        onSaved: (path, ok) => {
            if (!ok) {
                box.told(qsTr("The picture could not be saved"), true);
                return;
            }
            const then = box.next;
            box.next = "";
            if (then === "phone") {
                box.finish(false);
                box.sent(path);
                return;
            }
            if (Desk.alone)
                Desk.copyPicture(path);
            else
                sketch.copy();
            // Said where the user is a moment later.
            const away = box.origin !== 0;
            box.finish(true);
            if (away)
                Session.notify(qsTr("Picture saved"), qsTr("Ready to be pasted"), false);
            else
                box.told(qsTr("The picture is saved and ready to be pasted"), false);
        }
    }
    DeckText {
        anchors.centerIn: sketch
        visible: !sketch.ready
        text: qsTr("One moment …")
        color: Theme.quiet
    }

    Column {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: parent.top; topMargin: Theme.margin }
        width: 196
        spacing: 8
        Grid {
            columns: 2
            spacing: 8
            Repeater {
                model: box.tools
                DeckButton {
                    id: button
                    required property var modelData
                    width: (side.width - 8) / 2
                    height: 72
                    padding: 0
                    selected: sketch.tool === modelData.id
                    Accessible.name: modelData.label
                    onClicked: sketch.tool = modelData.id
                    Column {
                        anchors.centerIn: parent
                        spacing: 5
                        Glyph { anchors.horizontalCenter: parent.horizontalCenter; name: button.modelData.icon; tone: button.tone; size: 24 }
                        DeckText { anchors.horizontalCenter: parent.horizontalCenter; text: button.modelData.label; color: button.tone; font.pixelSize: 13; font.weight: Font.DemiBold }
                    }
                }
            }
        }
        Grid {
            columns: 6
            spacing: 4
            opacity: sketch.tool === "pen" || sketch.tool === "marker" ? 1 : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: Theme.quick } }
            Repeater {
                model: box.inks
                Rectangle {
                    id: dot
                    required property string modelData
                    readonly property bool chosen: Qt.colorEqual(sketch.ink, modelData)
                    readonly property int focusMargin: 2
                    width: (side.width - 20) / 6
                    height: 40
                    radius: 8
                    color: modelData
                    border.color: chosen ? Theme.accent : Theme.line
                    border.width: chosen ? 3 : 1
                    activeFocusOnTab: true
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: qsTr("Colour")
                    Keys.onReturnPressed: sketch.ink = modelData
                    Keys.onSpacePressed: sketch.ink = modelData
                    Tap { onHit: sketch.ink = dot.modelData }
                }
            }
        }
        DeckText {
            width: parent.width
            visible: sketch.tool === "cut" || sketch.tool === "hide"
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            lineHeight: 1.2
            text: sketch.tool === "cut" ? qsTr("Drag over what should stay.") : qsTr("Drag over what nobody should read.")
            color: Theme.quiet
            font.pixelSize: 14
        }
        DeckButton {
            width: parent.width
            height: 48
            icon: "undo"
            text: qsTr("Undo")
            enabled: sketch.steps > 0
            onClicked: sketch.undo()
        }
    }
    Column {
        anchors { right: parent.right; rightMargin: Theme.margin; bottom: parent.bottom; bottomMargin: Theme.margin }
        width: side.width
        spacing: 8
        Row {
            spacing: 8
            DeckButton { width: (side.width - 16) / 3; height: 48; padding: 0; icon: "phone"; Accessible.name: qsTr("To the phone"); enabled: sketch.ready; onClicked: box.keep("phone") }
            DeckButton {
                width: (side.width - 16) / 3; height: 48
                padding: 0
                icon: "trash"
                visible: !box.beside
                Accessible.name: qsTr("Into the trash")
                onClicked: {
                    Transfers.trash([box.path]);
                    box.finish(true);
                }
            }
            DeckButton { width: (side.width - 16) / 3; height: 48; padding: 0; icon: "close"; Accessible.name: qsTr("Close"); onClicked: box.close() }
        }
        DeckButton { id: done; objectName: "sketchDone"; width: parent.width; height: 56; primary: true; icon: "check"; text: qsTr("Done"); enabled: sketch.ready; onClicked: box.keep("copy") }
    }
}
