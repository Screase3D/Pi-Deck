import QtQuick
import PiDeck

// The frame around the focused control. There is only one, and it glides to
// the next control instead of jumping, so that the eye can follow it.
//
// Controls can describe how they want to be framed: `focusTarget` for another
// item, `focusMargin` for the distance and `radius` for the corners.
Rectangle {
    id: frame

    // Has to share the coordinates of the parent.
    property Item target
    readonly property bool wanted: Navigator.keyboard && !!target && target.activeFocusOnTab && target.visible && target.enabled
    readonly property Item subject: target?.focusTarget ?? target
    readonly property real margin: target?.focusMargin ?? 4
    readonly property var scrolled: wanted ? Navigator.scrollArea(target) : null
    // Changes with everything that brings a new set of controls. The frame
    // then appears in its new place, a glide across would only confuse.
    property string scene
    property bool placed: false
    property real arrival: 1
    onSceneChanged: placed = false

    function goal(): rect {
        const a = subject.mapToItem(parent, 0, 0);
        const b = subject.mapToItem(parent, subject.width, subject.height);
        return Qt.rect(a.x - margin, a.y - margin, b.x - a.x + 2 * margin, b.y - a.y + 2 * margin);
    }
    function follow(share: real): void {
        if (!subject)
            return;
        const to = goal();
        x += (to.x - x) * share;
        y += (to.y - y) * share;
        width += (to.width - width) * share;
        height += (to.height - height) * share;
    }
    // Call this when the target may have moved.
    function wake(): void {
        if (!wanted) {
            placed = false;
            return;
        }
        if (!placed || !Theme.motion)
            follow(1);
        if (!placed)
            arrive.restart();
        placed = true;
        settle.restart();
    }

    color: "transparent"
    border.width: 3
    border.color: Theme.text
    radius: Math.max(0, (subject?.radius ?? 0) + margin)
    opacity: wanted ? arrival : 0
    visible: opacity > 0
    z: 100

    NumberAnimation { id: arrive; target: frame; property: "arrival"; from: 0; to: 1; duration: Theme.normal }
    Behavior on radius { NumberAnimation { duration: Theme.quick } }

    onTargetChanged: Qt.callLater(wake)
    onWantedChanged: Qt.callLater(wake)

    Connections {
        target: frame.scrolled
        ignoreUnknownSignals: true
        function onContentXChanged(): void { frame.wake(); }
        function onContentYChanged(): void { frame.wake(); }
    }
    Connections {
        target: frame.wanted ? frame.target : null
        function onWidthChanged(): void { frame.wake(); }
        function onXChanged(): void { frame.wake(); }
        function onYChanged(): void { frame.wake(); }
    }
    // Draws only as long as something can still move.
    Timer {
        id: settle
        interval: 600
        onTriggered: frame.follow(1)
    }
    FrameAnimation {
        running: settle.running && frame.visible && Theme.motion
        // The same speed at every frame rate.
        onTriggered: frame.follow(1 - Math.exp(-22 * Math.min(0.05, frameTime)))
    }
}
