import QtQuick
import PiDeck

Meter {
    implicitHeight: 22
    textureSize: Qt.size(Math.ceil(width * Theme.scale), Math.ceil(height * Theme.scale))
    empty: Theme.empty
    colors: [Theme.cool, Theme.accentLight, Theme.accent, Theme.error]
    limits: [0.35, 0.6, 0.85]
}
