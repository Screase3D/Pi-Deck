import QtQuick
import PiDeck

// Handlers also see touches that a dialog on top has already taken. This one
// only counts what begins on something the user can reach.
TapHandler {
    id: tap

    readonly property bool down: pressed && reached
    property bool reached: false
    signal hit

    // Asked at the beginning, because the dialog may be gone at the end.
    onPressedChanged: if (pressed) reached = Navigator.reaches(tap.parent)
    onTapped: if (reached) hit()
}
