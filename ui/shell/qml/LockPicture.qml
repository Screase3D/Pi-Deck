import QtQuick
import PiDeck

// Draws the background of the start page for the lock screen, out of sight.
// The lock is a program of its own and only knows files.
Item {
    id: painter

    // What the picture depends on. A day later it may be another one.
    readonly property string wanted: [Prefs.background, Prefs.backgroundCut, Theme.bright, width, height, day].join(" ")
    property int day: 0
    property string drawn: ""
    readonly property bool allowed: Desk.alone && Session.canLock() && width > 0 && height > 0

    z: -1
    onWantedChanged: later.restart()
    onAllowedChanged: later.restart()
    Timer {
        id: later
        // Not while the interface is still getting ready.
        interval: 4000
        onTriggered: if (painter.allowed && painter.drawn !== painter.wanted) paper.active = true
    }
    Timer {
        interval: 600000
        repeat: true
        running: painter.allowed
        triggeredOnStart: true
        onTriggered: painter.day = Math.floor((Date.now() - new Date().getTimezoneOffset() * 60000) / 86400000)
    }
    Loader {
        id: paper
        active: false
        anchors.fill: parent
        sourceComponent: Item {
            id: sheet
            clip: true
            Backdrop {
                // The scenes are wide, their middle stays.
                width: Math.max(parent.width, parent.height * 1024 / 410)
                height: Math.max(parent.height, width * 410 / 1024)
                anchors.centerIn: parent
                choice: Prefs.background
                cut: Prefs.backgroundCut
                day: painter.day
                bare: true
            }
            Rectangle { anchors.fill: parent; color: Theme.night.ground; opacity: 0.45 }
            // The pictures are read in the background.
            Timer {
                interval: 2500
                running: true
                onTriggered: {
                    const wanted = painter.wanted;
                    const done = sheet.grabToImage(result => {
                        if (result.saveToFile(Session.lockPicture))
                            painter.drawn = wanted;
                        paper.active = false;
                    });
                    if (!done)
                        paper.active = false;
                }
            }
        }
    }
}
