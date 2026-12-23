import QtQuick
import PiDeck

// An icon from ui/shell/icons in any colour.
Image {
    id: glyph

    property string name
    property color tone: Theme.text
    property int size: 24

    width: size
    height: size
    // The colour without its transparency, which belongs to the opacity.
    source: name ? "image://glyph/" + name + "/" + String(tone).slice(-6) : ""
    sourceSize: Qt.size(Math.round(size * Theme.scale), Math.round(size * Theme.scale))
}
