import QtQuick
import PiDeck

// Which switches the quick menu has, and in which order.
Column {
    id: chooser

    spacing: 14
    TileList { id: kinds }
    readonly property var rest: Object.keys(kinds.names).filter(id => !kinds.chosen.includes(id))
    readonly property bool full: kinds.chosen.length >= kinds.most
    // The usual ones are kept as nothing, so that later versions may add some.
    function keep(list: var): void { Prefs.tiles = String(list) === String(kinds.standard) ? [] : list; }

    component Chip: QuickTile {
        required property string modelData
        objectName: "tile-" + modelData
        width: (chooser.width - 4 * 8) / 5
        icon: kinds.names[modelData].icon
        label: kinds.names[modelData].label
    }

    DeckText {
        width: parent.width
        text: qsTr("A tap takes a tile out or puts it at the end. Up to %1 fit.").arg(kinds.most)
        color: Theme.quiet
        wrapMode: Text.Wrap
    }
    Heading { text: qsTr("In the menu"); height: 28 }
    Flow {
        width: parent.width
        spacing: 8
        Repeater {
            model: kinds.chosen
            Chip {
                on: true
                // The last one stays, an empty list means the usual ones.
                enabled: kinds.chosen.length > 1
                onToggled: chooser.keep(kinds.chosen.filter(id => id !== modelData))
            }
        }
    }
    Heading { text: qsTr("Also available"); height: 28 }
    Flow {
        width: parent.width
        spacing: 8
        Repeater {
            model: chooser.rest
            Chip {
                enabled: !chooser.full
                onToggled: chooser.keep(kinds.chosen.concat([modelData]))
            }
        }
    }
    DeckButton {
        visible: Prefs.tiles.length > 0
        icon: "restart"
        text: qsTr("The usual ones")
        onClicked: Prefs.tiles = []
    }
}
