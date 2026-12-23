import QtQuick
import PiDeck

DeckText {
    font.family: Theme.display
    font.weight: Font.Bold
    font.pixelSize: 19
    Accessible.role: Accessible.Heading
    Accessible.name: text
}
