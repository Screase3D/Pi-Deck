import QtQuick
import PiDeck

Meter {
    implicitHeight: 22
    textureSize: Qt.size(Math.ceil(width * Theme.scale), Math.ceil(height * Theme.scale))
    empty: Theme.empty
    colors: [Theme.cool, Theme.accentLight, Theme.accent, Theme.error]
    limits: [0.35, 0.6, 0.85]
    // Bars light up one after the other. Only a new bar is drawn, so this
    // costs nearly nothing.
    Behavior on value { NumberAnimation { duration: Theme.slow; easing.type: Easing.OutCubic } }
}
