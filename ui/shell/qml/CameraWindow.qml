import QtQuick
import QtQuick.Window
import PiDeck

// The camera as a program of its own, started with `pideck-shell --camera`.
// Always dark, so that nothing outshines the picture.
Window {
    id: window

    width: 1024
    height: 600
    minimumWidth: 640
    minimumHeight: 375
    visible: false
    color: "black"
    title: qsTr("Camera")

    Binding { target: Theme; property: "accentName"; value: Prefs.accent }
    Binding { target: Theme; property: "motion"; value: Prefs.motion }
    Binding {
        target: Theme
        property: "scale"
        value: Math.max(0.5, Math.min(window.width / 1024, window.height / 600))
    }

    Binding {
        target: Tint
        property: "means"
        // On a desktop nobody has ever looked.
        value: Prefs.tintMeans && Session.own ? ({ curves: Prefs.tintMeans.includes("curves"), matrix: Prefs.tintMeans.includes("matrix") }) : ({})
    }
    Binding {
        target: Tint
        property: "chosen"
        value: ({ saturation: Prefs.tintSaturation, contrast: Prefs.tintContrast, black: Prefs.tintBlack, mid: Prefs.tintMid, red: Prefs.tintRed, green: Prefs.tintGreen, blue: Prefs.tintBlue })
    }
    Binding { target: Navigator; property: "scope"; value: viewer.shown ? viewer : stage }
    Binding { target: Navigator; property: "smooth"; value: Theme.motion }

    // What counts only for now stays here, the rest is kept.
    property string mode: "photo"
    property real ev: 0
    property real zoom: 1
    Binding {
        target: Camera
        property: "setup"
        value: ({ number: Prefs.cameraNumber, ev: window.ev, balance: Prefs.cameraBalance, zoom: window.zoom, turn: Prefs.cameraTurn, mirrored: Prefs.cameraMirrored })
    }
    // Nobody is looking while another program is in front, but a film goes on.
    Binding {
        target: Camera
        property: "wanted"
        value: window.visible && (window.active || Camera.filming || still.running)
    }
    // Going from one window to the next takes a moment.
    Timer { id: still; interval: 1500; running: !window.active }

    property int left: 0
    readonly property bool counting: count.running
    Timer {
        id: count
        interval: 1000
        repeat: true
        onTriggered: {
            if (--window.left <= 0) {
                stop();
                window.release();
            }
        }
    }
    function press(): void {
        if (Camera.filming) {
            Camera.stopFilm();
        } else if (counting) {
            count.stop();
        } else if (Camera.state === "live") {
            if (Prefs.cameraTimer > 0) {
                left = Prefs.cameraTimer;
                count.start();
            } else {
                release();
            }
        }
    }
    function release(): void {
        if (mode === "video")
            Camera.startVideo(Prefs.cameraSound);
        else
            Camera.takePhoto();
    }

    // For the test that looks at every page.
    function screenshotPages(): var { return ["camera", "camera-settings", "camera-film", "camera-shot"]; }
    function showForScreenshot(name: string): void {
        drawer.open = name === "camera-settings";
        window.mode = name === "camera-film" ? "video" : "photo";
        viewer.at = name === "camera-shot" && Camera.shots.length > 0 ? 0 : -1;
    }

    Connections {
        target: Camera
        function onFlash(): void { flash.restart(); }
        function onFailed(reason: string): void {
            toast.show(reason === "ffmpeg" ? qsTr("Videos need the package ffmpeg") : qsTr("That did not work: %1").arg(reason), true);
        }
    }

    FocusScope {
        id: stage
        width: window.width / Theme.scale
        height: window.height / Theme.scale
        scale: Theme.scale
        transformOrigin: Item.TopLeft
        focus: true
        layer.enabled: Tint.painting && GraphicsInfo.api !== GraphicsInfo.Software
        layer.textureSize: Qt.size(window.width, window.height)
        layer.effect: TintEffect {}

        Keys.onPressed: event => {
            switch (event.key) {
            case Qt.Key_Left:
            case Qt.Key_Right:
                if (viewer.shown) {
                    viewer.step(event.key === Qt.Key_Left ? -1 : 1);
                    break;
                }
                // falls through
            case Qt.Key_Up:
            case Qt.Key_Down:
                Navigator.move(viewer.shown ? viewer : stage, event.key);
                break;
            case Qt.Key_Escape:
            case Qt.Key_Back:
                if (viewer.shown)
                    viewer.at = -1;
                else if (drawer.open)
                    drawer.open = false;
                else if (!Camera.filming)
                    window.close();
                break;
            case Qt.Key_Space:
            case Qt.Key_Return:
            case Qt.Key_Enter:
            case Qt.Key_Camera:
                if (!event.isAutoRepeat && !viewer.shown)
                    window.press();
                break;
            default:
                return;
            }
            event.accepted = true;
        }

        // ------------------------------------------------------ the picture

        // Also below the picture, for the shader.
        Rectangle { anchors.fill: parent; color: "black" }
        Item {
            id: field
            anchors { left: parent.left; right: side.left; top: parent.top; bottom: parent.bottom }
            // As large as it fits, also on its side.
            Item {
                id: view
                readonly property bool aside: Prefs.cameraTurn % 180 !== 0
                readonly property real ratio: aside ? 1 / Camera.ratio : Camera.ratio
                anchors.centerIn: parent
                width: Math.min(field.width, field.height * ratio)
                height: width / ratio
                opacity: Camera.state === "live" ? 1 : 0.35
                Behavior on opacity { NumberAnimation { duration: Theme.normal } }
                CameraView {
                    anchors.centerIn: parent
                    width: view.aside ? view.height : view.width
                    height: view.aside ? view.width : view.height
                    // The camera takes care of 180 degrees itself.
                    rotation: view.aside ? Prefs.cameraTurn : 0
                }
                Rectangle {
                    id: light
                    anchors.fill: parent
                    color: "white"
                    opacity: 0
                    SequentialAnimation {
                        id: flash
                        PropertyAction { target: light; property: "opacity"; value: 0.9 }
                        NumberAnimation { target: light; property: "opacity"; to: 0; duration: 350; easing.type: Easing.OutCubic }
                    }
                }
                TapHandler { onTapped: drawer.open = false }
            }
            DeckText {
                anchors.centerIn: parent
                visible: window.counting
                text: window.left
                color: "white"
                font { family: Theme.display; weight: Font.ExtraBold; pixelSize: 180 }
            }

            // How the film is going.
            Rectangle {
                anchors { left: parent.left; top: parent.top; margins: 16 }
                visible: Camera.filming
                width: filmText.width + 52
                height: 40
                radius: 20
                color: Qt.rgba(0, 0, 0, 0.6)
                Rectangle {
                    x: 16; anchors.verticalCenter: parent.verticalCenter
                    width: 12; height: 12; radius: 6
                    color: Theme.error
                    SequentialAnimation on opacity {
                        running: Camera.filming && Theme.motion
                        loops: Animation.Infinite
                        NumberAnimation { to: 0.2; duration: 600 }
                        NumberAnimation { to: 1; duration: 600 }
                    }
                }
                DeckText {
                    id: filmText
                    x: 38; anchors.verticalCenter: parent.verticalCenter
                    color: "white"
                    font { family: Theme.display; weight: Font.Bold; pixelSize: 17 }
                    text: Math.floor(Camera.seconds / 60) + ":" + String(Camera.seconds % 60).padStart(2, "0")
                }
            }

            // Something is wrong with the camera itself.
            Panel {
                readonly property string trouble: ["missing", "none", "busy", "failed"].includes(Camera.state) ? Camera.state : ""
                anchors.centerIn: parent
                visible: trouble !== ""
                width: Math.min(parent.width - 48, 560)
                height: words.height + 40
                Column {
                    id: words
                    anchors { left: parent.left; right: parent.right; margins: 24; verticalCenter: parent.verticalCenter }
                    spacing: 12
                    Heading {
                        width: parent.width
                        font.pixelSize: 22
                        text: ({ missing: qsTr("The camera programs are missing"), none: qsTr("No camera found"), busy: qsTr("Another program has the camera"), failed: qsTr("The camera does not answer") })[Camera.state] ?? ""
                    }
                    DeckText {
                        width: parent.width
                        wrapMode: Text.Wrap
                        elide: Text.ElideNone
                        color: Theme.quiet
                        text: ({
                            missing: qsTr("Install the package rpicam-apps, it comes from Raspberry Pi."),
                            none: qsTr("Switch the deck off and check the ribbon cable at both ends. The contacts face the ones of the socket, and the latch has to be closed. On the camera board, press on the small connector at the lens as well."),
                            busy: qsTr("Close it and try again."),
                            failed: qsTr("Often it is the cable: switch the deck off and plug it in again at both ends.") + (Camera.problem ? "\n\n" + Camera.problem : "")
                        })[Camera.state] ?? ""
                    }
                    DeckButton { text: qsTr("Try again"); icon: "refresh"; primary: true; onClicked: Camera.retry() }
                }
            }
            // The picture comes, but it cannot be right.
            Rectangle {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
                visible: Camera.state === "live" && Camera.hint !== "" && !Camera.filming && !drawer.open
                height: hint.height + 24
                radius: Theme.radius
                color: Qt.rgba(Theme.surface.r, Theme.surface.g, Theme.surface.b, 0.92)
                border.color: Theme.line
                DeckText {
                    id: hint
                    anchors { left: parent.left; right: parent.right; margins: 16; verticalCenter: parent.verticalCenter }
                    wrapMode: Text.Wrap
                    elide: Text.ElideNone
                    font.pixelSize: 15
                    text: Camera.hint === "red" ? qsTr("The picture is almost only red. Some camera boards have a red light that shines into the lens, so cover it with black tape. If that is not it, switch off and press the small connector at the lens and the ribbon cable in again.")
                        : qsTr("The picture is black. Is there still a film or a cap on the lens?")
                }
            }
            Toast { id: toast; anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 20 } }
        }

        // ---------------------------------------------------------- settings

        Rectangle {
            id: drawer
            property bool open: false
            anchors { right: side.left; top: parent.top; bottom: parent.bottom }
            width: 372
            color: Qt.rgba(Theme.ground.r, Theme.ground.g, Theme.ground.b, 0.94)
            visible: opacity > 0
            enabled: open
            opacity: open ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Theme.quick } }
            MouseArea { anchors.fill: parent }
            Flickable {
                anchors.fill: parent
                contentHeight: rows.height + 32
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: rows
                    x: 16; y: 16
                    width: parent.width - 32
                    spacing: 8
                    component Label: DeckText { color: Theme.quiet; font.pixelSize: 14; topPadding: 4 }
                    Label { text: qsTr("Turn"); topPadding: 0 }
                    Segmented {
                        width: parent.width
                        stretch: true
                        padding: 4
                        options: [0, 90, 180, 270].map(d => ({ value: d, label: d + "°" }))
                        current: Prefs.cameraTurn
                        onPicked: value => Prefs.cameraTurn = value
                    }
                    SwitchRow { width: parent.width; label: qsTr("Mirror"); on: Prefs.cameraMirrored; onToggled: Prefs.cameraMirrored = !Prefs.cameraMirrored }
                    Label { text: qsTr("Exposure") }
                    Row {
                        width: parent.width
                        spacing: 8
                        DeckSlider {
                            width: parent.width - 60
                            from: -3; to: 3; step: 0.5
                            value: window.ev
                            Accessible.name: qsTr("Exposure")
                            onMoved: value => window.ev = value
                        }
                        DeckText { anchors.verticalCenter: parent.verticalCenter; width: 52; horizontalAlignment: Text.AlignRight; font.weight: Font.DemiBold; text: (window.ev > 0 ? "+" : "") + Fmt.number(window.ev, 1) }
                    }
                    Label { text: qsTr("Light") }
                    Grid {
                        width: parent.width
                        columns: 3
                        spacing: 6
                        Repeater {
                            model: [
                                { value: "auto", label: qsTr("Automatic") }, { value: "daylight", label: qsTr("Sun") }, { value: "cloudy", label: qsTr("Clouds") },
                                { value: "tungsten", label: qsTr("Bulb") }, { value: "fluorescent", label: qsTr("Tube") }, { value: "indoor", label: qsTr("Indoors") }
                            ]
                            DeckButton {
                                required property var modelData
                                width: (rows.width - 12) / 3
                                padding: 4
                                text: modelData.label
                                selected: Prefs.cameraBalance === modelData.value
                                onClicked: Prefs.cameraBalance = modelData.value
                            }
                        }
                    }
                    Label { text: qsTr("Zoom") }
                    Segmented {
                        width: parent.width
                        stretch: true
                        options: [1, 1.5, 2, 4].map(z => ({ value: z, label: Fmt.number(z, z % 1 ? 1 : 0) + " ×" }))
                        current: window.zoom
                        onPicked: value => window.zoom = value
                    }
                    Label { text: qsTr("Self-timer") }
                    Segmented {
                        width: parent.width
                        stretch: true
                        options: [{ value: 0, label: qsTr("Off") }, { value: 3, label: "3 s" }, { value: 10, label: "10 s" }]
                        current: Prefs.cameraTimer
                        onPicked: value => Prefs.cameraTimer = value
                    }
                    SwitchRow { width: parent.width; label: qsTr("Sound in videos"); detail: qsTr("From the microphone in use"); on: Prefs.cameraSound; onToggled: Prefs.cameraSound = !Prefs.cameraSound }
                    Label { visible: several.visible; text: qsTr("Camera") }
                    Segmented {
                        id: several
                        width: parent.width
                        stretch: true
                        visible: Camera.sensors.length > 1
                        options: Camera.sensors.map(s => ({ value: s.number, label: s.name.toUpperCase() }))
                        current: Prefs.cameraNumber
                        onPicked: value => Prefs.cameraNumber = value
                    }
                }
            }
        }

        // ----------------------------------------------------- what to press

        Rectangle {
            id: side
            anchors { right: parent.right; top: parent.top; bottom: parent.bottom }
            width: 224
            color: Theme.ground
            Row {
                anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 16 }
                spacing: 12
                DeckButton { width: 90; padding: 0; icon: "settings"; selected: drawer.open; Accessible.name: qsTr("Settings"); onClicked: drawer.open = !drawer.open }
                DeckButton { width: 90; padding: 0; icon: "close"; enabled: !Camera.filming; Accessible.name: qsTr("Close"); onClicked: window.close() }
            }
            Column {
                anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 92 }
                spacing: 8
                Repeater {
                    model: [{ value: "photo", icon: "camera", label: qsTr("Photo") }, { value: "video", icon: "video", label: qsTr("Video") }]
                    DeckButton {
                        required property var modelData
                        width: 192
                        text: modelData.label
                        icon: modelData.icon
                        selected: window.mode === modelData.value
                        enabled: !Camera.filming && !window.counting
                        onClicked: window.mode = modelData.value
                    }
                }
            }
            Rectangle {
                id: shutter
                objectName: "shutter"
                anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 246 }
                width: 128; height: 128; radius: 64
                color: "transparent"
                border { width: activeFocus ? 7 : 5; color: Theme.text }
                activeFocusOnTab: true
                focus: true
                opacity: Camera.state === "live" || Camera.filming ? 1 : 0.4
                Accessible.role: Accessible.Button
                Accessible.name: Camera.filming ? qsTr("Stop") : window.mode === "photo" ? qsTr("Take a photo") : qsTr("Start")
                Accessible.onPressAction: window.press()
                Rectangle {
                    readonly property bool square: Camera.filming || window.counting
                    anchors.centerIn: parent
                    width: square ? 48 : tap.down ? 92 : 102
                    height: width
                    radius: square ? 8 : width / 2
                    color: window.mode === "photo" ? Theme.text : Theme.accent
                    Behavior on width { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }
                    Behavior on radius { NumberAnimation { duration: Theme.quick } }
                }
                Tap { id: tap; margin: 10; onHit: { shutter.forceActiveFocus(); window.press(); } }
            }
            // The last one, leads to all of them.
            Rectangle {
                id: last
                readonly property var shot: Camera.shots.length > 0 ? Camera.shots[0] : null
                anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 20 }
                width: 192; height: 144
                radius: Theme.buttonRadius
                color: Theme.surface
                border { width: activeFocus ? 2 : 1; color: activeFocus ? Theme.text : Theme.line }
                activeFocusOnTab: shot !== null
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Your pictures")
                Keys.onReturnPressed: viewer.show(0)
                Keys.onEnterPressed: viewer.show(0)
                Image {
                    anchors { fill: parent; margins: 3 }
                    source: last.shot?.picture ?? ""
                    sourceSize.width: 400
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    cache: false
                }
                Glyph { anchors.centerIn: parent; visible: last.shot?.video ?? false; name: "play"; tone: "white"; size: 40 }
                DeckText { anchors.centerIn: parent; visible: !last.shot; text: qsTr("No pictures yet"); color: Theme.quiet; font.pixelSize: 14 }
                Tap { onHit: if (last.shot) viewer.show(0) }
            }
        }

        // -------------------------------------------------------- the shots

        Rectangle {
            id: viewer
            property int at: -1
            readonly property bool shown: at >= 0
            readonly property var shot: shown && at < Camera.shots.length ? Camera.shots[at] : null
            // The last one is gone.
            onShotChanged: if (shown && !shot) at = Camera.shots.length - 1
            function show(index: int): void {
                drawer.open = false;
                at = index;
                next.forceActiveFocus();
            }
            function step(by: int): void { at = Math.max(0, Math.min(Camera.shots.length - 1, at + by)); }
            onShownChanged: if (!shown) shutter.forceActiveFocus()
            anchors.fill: parent
            color: "black"
            visible: shown
            MouseArea { anchors.fill: parent }
            Image {
                id: big
                anchors { left: parent.left; right: parent.right; top: parent.top; bottom: bar.top }
                source: viewer.shot?.picture ?? ""
                sourceSize: Qt.size(1536, 1152)
                fillMode: Image.PreserveAspectFit
                asynchronous: true
                autoTransform: true
                cache: false
            }
            Rectangle {
                anchors.centerIn: big
                visible: viewer.shot?.video ?? false
                width: 104; height: 104; radius: 52
                color: Qt.rgba(0, 0, 0, 0.55)
                Glyph { anchors.centerIn: parent; name: "play"; tone: "white"; size: 52 }
                Tap { onHit: Programs.open(viewer.shot.path) }
            }
            Rectangle {
                id: bar
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                height: 72
                color: Theme.ground
                Row {
                    anchors { left: parent.left; leftMargin: Theme.margin; verticalCenter: parent.verticalCenter }
                    spacing: 8
                    DeckButton { width: 56; padding: 0; icon: "back"; enabled: viewer.at > 0; Accessible.name: qsTr("Newer"); onClicked: viewer.step(-1) }
                    DeckButton { id: next; width: 56; padding: 0; icon: "forward"; enabled: viewer.at < Camera.shots.length - 1; Accessible.name: qsTr("Older"); onClicked: viewer.step(1) }
                    DeckText { anchors.verticalCenter: parent.verticalCenter; leftPadding: 10; text: qsTr("%1 of %2").arg(viewer.at + 1).arg(Camera.shots.length); color: Theme.quiet }
                }
                Row {
                    anchors { right: parent.right; rightMargin: Theme.margin; verticalCenter: parent.verticalCenter }
                    spacing: 8
                    DeckButton { visible: viewer.shot?.video ?? false; icon: "play"; text: qsTr("Play"); onClicked: Programs.open(viewer.shot.path) }
                    DeckButton { icon: "trash"; text: qsTr("Into the trash"); onClicked: Camera.remove(viewer.shot.path) }
                    DeckButton { icon: "close"; text: qsTr("Close"); onClicked: viewer.at = -1 }
                }
            }
        }
        FocusFrame { target: window.activeFocusItem; scene: viewer.shown + " " + drawer.open }
    }
}
