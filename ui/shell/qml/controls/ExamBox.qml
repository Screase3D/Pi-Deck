import QtQuick
import PiDeck

// Questions of the self test that only the user can answer. Fills the screen,
// because its edges are one of them.
Item {
    id: box

    // `question` with a `title`, a `text` and maybe a `picture`, `edges`,
    // `touch` or `keys`.
    property string kind
    property var question: ({})
    property var callback: null
    property bool shown: false
    signal closed

    // The answer is `yes`, `no`, `again` or `skip`, or what was found: a map
    // with `outcome`, `reason` and `facts`.
    function ask(kind: string, question: var, callback: var): void {
        box.kind = kind;
        box.question = question;
        box.callback = callback;
        target = 0;
        misses = 0;
        off = 0;
        fingers = 0;
        pressed = [];
        shown = true;
        opacity = 1;
        if (kind === "keys")
            catcher.forceActiveFocus();
        else if (kind === "touch")
            leave.forceActiveFocus();
        else
            yes.forceActiveFocus();
    }
    function finish(answer: var): void {
        if (!shown)
            return;
        shown = false;
        opacity = 0;
        const run = callback;
        callback = null;
        closed();
        if (run)
            run(answer);
    }
    function close(): void { finish("skip"); }

    visible: shown || opacity > 0
    opacity: 0
    Behavior on opacity { NumberAnimation { duration: Theme.normal; easing.type: Easing.OutCubic } }

    Rectangle { anchors.fill: parent; color: Theme.ground; opacity: box.kind === "question" ? 0.85 : 1 }
    MouseArea { anchors.fill: parent; enabled: box.shown }

    // ------------------------------------------------------- edges
    Rectangle {
        anchors.fill: parent
        visible: box.kind === "edges"
        color: "transparent"
        border { color: Theme.accent; width: 4 }
    }
    Repeater {
        model: box.kind === "edges" ? 4 : 0
        // Lines of one pixel only look even if nothing scales the picture.
        Item {
            required property int index
            x: index % 2 ? box.width - width - 24 : 24
            y: index > 1 ? box.height - height - 24 : 24
            width: 96
            height: 64
            clip: true
            Repeater {
                model: 48
                Rectangle { required property int index; x: index * 2 / Theme.scale; width: 1 / Theme.scale; height: 64; color: Theme.text; antialiasing: false }
            }
        }
    }

    // ------------------------------------------------------- touch
    readonly property var spots: [[70, 70], [width - 70, 70], [width - 70, height - 70], [70, height - 70], [width / 2, 150]]
    property int target: 0
    property int misses: 0
    // Furthest away from a target, in pixels.
    property int off: 0
    property int fingers: 0
    readonly property bool several: target >= spots.length
    function hit(x: real, y: real): void {
        if (several)
            return;
        const distance = Math.round(Math.hypot(x - spots[target][0], y - spots[target][1]) * Theme.scale);
        if (distance > 90 && ++misses < 3)
            return;
        misses = 0;
        off = Math.max(off, distance);
        target++;
    }
    function judge(found: int): void {
        const facts = qsTr("up to %1 px off, %2 fingers").arg(off).arg(found);
        finish(off > 45 ? { outcome: "doubt", reason: "off-target", facts: facts } : found < 2 ? { outcome: "doubt", reason: "one-finger", facts: facts } : { outcome: "passed", reason: "", facts: facts });
    }
    MultiPointTouchArea {
        id: area
        anchors { fill: parent; bottomMargin: box.several ? 90 : 0 }
        enabled: box.shown && box.kind === "touch"
        mouseEnabled: true
        minimumTouchPoints: 1
        maximumTouchPoints: 10
        onPressed: points => {
            if (!box.several)
                box.hit(points[0].x, points[0].y);
        }
        onTouchUpdated: points => {
            if (!box.several)
                return;
            box.fingers = Math.max(box.fingers, points.length);
            if (points.length >= 2)
                settle.restart();
        }
    }
    // Maybe there are even more to come.
    Timer { id: settle; interval: 700; onTriggered: box.judge(box.fingers) }
    Repeater {
        model: box.kind === "touch" ? box.spots.length : 0
        Rectangle {
            id: spot
            required property int index
            readonly property bool next: index === box.target
            x: box.spots[index][0] - width / 2
            y: box.spots[index][1] - height / 2
            width: 76; height: 76; radius: 38
            color: index < box.target ? Theme.accent : "transparent"
            border { color: next ? Theme.accent : Theme.line; width: next ? 4 : 2 }
            Rectangle { anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: parent.next ? Theme.accent : Theme.line; visible: parent.index >= box.target }
            SequentialAnimation on scale {
                running: spot.next && box.shown && Theme.motion
                loops: Animation.Infinite
                NumberAnimation { from: 1; to: 1.14; duration: 420; easing.type: Easing.InOutQuad }
                NumberAnimation { from: 1.14; to: 1; duration: 420; easing.type: Easing.InOutQuad }
            }
        }
    }

    // ------------------------------------------------------- keys
    readonly property var wanted: [
        { key: Qt.Key_Up, label: "↑" }, { key: Qt.Key_Down, label: "↓" }, { key: Qt.Key_Left, label: "←" }, { key: Qt.Key_Right, label: "→" },
        { key: Qt.Key_Return, label: "Enter" }, { key: Qt.Key_Space, label: qsTr("Space") }
    ]
    property var pressed: []
    Item {
        id: catcher
        Keys.onPressed: event => {
            if (event.key === Qt.Key_Escape || event.key === Qt.Key_Back)
                return;
            event.accepted = true;
            const key = event.key === Qt.Key_Enter ? Qt.Key_Return : event.key;
            if (event.isAutoRepeat || box.pressed.includes(key) || !box.wanted.some(w => w.key === key))
                return;
            box.pressed = box.pressed.concat([key]);
            if (box.pressed.length === box.wanted.length)
                enough.start();
        }
    }
    Timer { id: enough; interval: 350; onTriggered: box.finish({ outcome: "passed", reason: "", facts: "" }) }

    // ------------------------------------------------------- words
    Panel {
        anchors.centerIn: parent
        anchors.verticalCenterOffset: box.kind === "touch" ? 40 : 0
        width: 560
        height: content.height + 48
        MouseArea { anchors.fill: parent; enabled: box.kind !== "touch" }
        Column {
            id: content
            x: 24; y: 24
            width: parent.width - 48
            spacing: 12
            Heading {
                width: parent.width
                font.pixelSize: 22
                wrapMode: Text.Wrap
                text: box.kind === "touch" && box.several ? qsTr("Now two fingers at once") : box.question.title ?? ""
            }
            Image {
                width: parent.width
                height: visible ? 250 : 0
                visible: !!box.question.picture
                source: box.question.picture ?? ""
                fillMode: Image.PreserveAspectFit
                asynchronous: true
                cache: false
            }
            DeckText {
                width: parent.width
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                lineHeight: 1.2
                color: Theme.quiet
                visible: text !== ""
                text: box.kind === "touch" && box.several ? qsTr("Put them anywhere on the screen.") : box.question.text ?? ""
            }
            Row {
                visible: box.kind === "keys"
                spacing: 8
                Repeater {
                    model: box.wanted
                    Rectangle {
                        required property var modelData
                        readonly property bool done: box.pressed.includes(modelData.key)
                        width: modelData.label.length > 5 ? 126 : modelData.label.length > 2 ? 84 : 58
                        height: 56
                        radius: 8
                        color: done ? Theme.accent : Theme.raised
                        border.color: done ? Theme.accent : Theme.line
                        DeckText { anchors.centerIn: parent; text: parent.modelData.label; color: parent.done ? Theme.accentText : Theme.text; font.family: Theme.display; font.pixelSize: 19 }
                    }
                }
            }
            Row {
                anchors.right: parent.right
                spacing: 10
                DeckButton {
                    id: leave
                    height: 52
                    text: box.kind === "touch" && box.several ? qsTr("Only one works") : qsTr("Skip")
                    activeFocusOnTab: box.kind !== "keys"
                    onClicked: box.kind === "touch" && box.several ? box.judge(1) : box.finish("skip")
                }
                DeckButton {
                    height: 52
                    visible: box.question.again === true
                    icon: "refresh"
                    text: qsTr("Again")
                    onClicked: box.finish("again")
                }
                DeckButton {
                    objectName: "no"
                    height: 52
                    visible: box.kind !== "touch" && box.kind !== "keys"
                    text: qsTr("No")
                    onClicked: box.finish("no")
                }
                DeckButton {
                    id: yes
                    objectName: "yes"
                    height: 52
                    visible: box.kind !== "touch" && box.kind !== "keys"
                    primary: true
                    text: qsTr("Yes")
                    onClicked: box.finish("yes")
                }
            }
        }
    }
}
