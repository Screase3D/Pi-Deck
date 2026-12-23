import QtQuick
import PiDeck

Meter {
    implicitHeight: 22
    contentsScale: Theme.scale
    empty: Theme.empty
    colors: [Theme.cool, Theme.accentLight, Theme.accent, Theme.error]
    limits: [0.35, 0.6, 0.85]
}
