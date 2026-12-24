import QtQuick
import PiDeck

// Shows what a screen does with colours, so its own colours are fixed.
Item {
    id: test

    component Caption: DeckText { color: Theme.quiet; font.pixelSize: 13 }
    // Fields that hardly differ from what they lie on.
    component Steps: Rectangle {
        id: steps
        property real base: 0
        property real step: 0.02
        Row {
            anchors.fill: parent
            Repeater {
                model: 6
                Item {
                    id: field
                    required property int index
                    readonly property real shade: steps.base + steps.step * (index + 1)
                    width: steps.width / 6
                    height: steps.height
                    Rectangle {
                        anchors { fill: parent; margins: 9 }
                        color: Qt.rgba(field.shade, field.shade, field.shade, 1)
                    }
                }
            }
        }
        color: Qt.rgba(base, base, base, 1)
        height: 52
    }

    Column {
        anchors { left: parent.left; right: parent.right }
        spacing: 6
        Row {
            width: parent.width
            height: test.height - 170
            Repeater {
                model: ["mountains", "lighthouse"]
                Image {
                    required property string modelData
                    width: parent.width / 2
                    height: parent.height
                    source: Scenes.source(modelData + ".jpg")
                    sourceSize.width: 1024
                    fillMode: Image.PreserveAspectCrop
                }
            }
        }
        Row {
            width: parent.width
            height: 36
            Repeater {
                model: 11
                Rectangle {
                    required property int index
                    width: parent.width / 11
                    height: 36
                    color: Qt.rgba(index / 10, index / 10, index / 10, 1)
                }
            }
        }
        Row {
            width: parent.width
            height: 36
            Repeater {
                model: ["#D01F1F", "#E8703A", "#E8B023", "#2F9E44", "#1C7F9E", "#2B4FC2", "#8A3FC2", "#8D5A3A", "#D79C74", "#F1C9A8"]
                Rectangle {
                    required property color modelData
                    width: parent.width / 10
                    height: 36
                    color: modelData
                }
            }
        }
        Caption { width: parent.width; text: qsTr("The more of the twelve fields you see, the better. Black should be black, not grey.") }
        Row {
            width: parent.width
            Steps { width: parent.width / 2; base: 0; step: 0.025 }
            Steps { width: parent.width / 2; base: 1; step: -0.025 }
        }
    }
}
