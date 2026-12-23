import QtQuick
import PiDeck

// Holds the pages. Each one is built once and stays, so coming back is
// instant and nothing the user had started gets lost.
Item {
    id: host

    // Name of a page and its file.
    property var sources: ({})
    // Decides in which direction a change moves.
    property var order: []
    property string route
    // Space above every page but the start page, which reaches behind the header.
    property real headerHeight: 0

    property Item front: null
    readonly property Item page: front?.item ?? null
    signal arrived

    function loaderOf(name: string): Item {
        for (let i = 0; i < loaders.count; ++i) {
            if (loaders.itemAt(i).modelData === name)
                return loaders.itemAt(i);
        }
        return null;
    }
    function show(name: string): void {
        const next = loaderOf(name);
        if (!next || next === front)
            return;
        change.complete();
        const last = front;
        next.asynchronous = false;
        next.wanted = true;
        front = next;
        if (last && Theme.motion) {
            const side = order.indexOf(next.modelData) > order.indexOf(last.modelData) ? 1 : -1;
            leaveFade.target = leaveMove.target = last;
            enterFade.target = enterMove.target = next;
            enterMove.from = side * 44;
            leaveMove.to = side * -30;
            next.x = enterMove.from;
            // Only visible items can take the focus.
            next.opacity = 0.01;
            change.start();
        } else {
            if (last)
                last.opacity = 0;
            next.x = 0;
            next.opacity = 1;
        }
        arrived();
    }

    onRouteChanged: show(route)
    Component.onCompleted: show(route)

    Repeater {
        id: loaders
        model: Object.keys(host.sources)
        Loader {
            id: loader
            required property string modelData
            property bool wanted: false
            active: wanted
            source: host.sources[modelData]
            y: modelData === "start" ? 0 : host.headerHeight
            width: host.width
            height: host.height - y
            opacity: 0
            visible: opacity > 0
            enabled: host.front === loader
            onLoaded: item.shown = Qt.binding(() => host.front === loader)
        }
    }

    ParallelAnimation {
        id: change
        NumberAnimation { id: leaveFade; property: "opacity"; to: 0; duration: Theme.quick; easing.type: Easing.OutQuad }
        NumberAnimation { id: leaveMove; property: "x"; duration: Theme.normal; easing.type: Easing.OutCubic }
        SequentialAnimation {
            PauseAnimation { duration: Theme.quick / 3 }
            ParallelAnimation {
                NumberAnimation { id: enterFade; property: "opacity"; to: 1; duration: Theme.normal; easing.type: Easing.OutQuad }
                NumberAnimation { id: enterMove; property: "x"; to: 0; duration: Theme.normal * 1.3; easing.type: Easing.OutCubic }
            }
        }
    }

    // Builds the other pages while nothing else happens, a bit per frame.
    Timer {
        interval: 700
        running: true
        repeat: true
        onTriggered: {
            for (let i = 0; i < loaders.count; ++i) {
                const loader = loaders.itemAt(i);
                if (!loader.wanted) {
                    loader.asynchronous = true;
                    loader.wanted = true;
                    return;
                }
            }
            running = false;
        }
    }
}
