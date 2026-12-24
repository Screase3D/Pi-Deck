import QtQuick 2.15

// Letters for a deck without a keyboard. The session has a better one, but
// that does not run yet.
Rectangle {
    id: pad

    property bool german: false
    property bool upper: false
    property bool signs: false
    signal typed(string text)
    signal erased
    signal finished

    readonly property var letters: german
        ? ["1234567890ß", "qwertzuiopü", "asdfghjklöä", "yxcvbnm,.-"]
        : ["1234567890-", "qwertyuiop'", "asdfghjkl;@", "zxcvbnm,./"]
    readonly property var others: ["1234567890=", "!\"§$%&/()[]", "{}<>|\\~*+#'", "^°`´?@€;:_"]

    height: 268
    color: "#1E1D1B"
    border.color: "#45423C"

    // Between the keys nothing below may be hit.
    MouseArea { anchors.fill: parent }
    Column {
        anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 8 }
        spacing: 5
        Repeater {
            model: 4
            Row {
                id: line
                required property int index
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 5
                Repeater {
                    model: (pad.signs ? pad.others : pad.letters)[line.index].split("")
                    Key {
                        required property string modelData
                        width: 80
                        height: 47
                        text: pad.upper && !pad.signs && modelData !== "ß" ? modelData.toUpperCase() : modelData
                        onUsed: {
                            pad.typed(text);
                            pad.upper = false;
                        }
                    }
                }
            }
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 5
            Key { width: 100; height: 47; icon: "up"; label: "Shift"; on: pad.upper; enabled: !pad.signs; onUsed: pad.upper = !pad.upper }
            Key { width: 100; height: 47; text: pad.signs ? "abc" : "#+="; onUsed: pad.signs = !pad.signs }
            Key { width: 420; height: 47; label: "Space"; onUsed: pad.typed(" ") }
            Key { width: 100; height: 47; icon: "backspace"; label: "Backspace"; onUsed: pad.erased() }
            Key { width: 100; height: 47; icon: "forward"; label: "Enter"; strong: true; onUsed: pad.finished() }
        }
    }
}
