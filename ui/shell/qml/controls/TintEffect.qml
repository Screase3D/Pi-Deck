import QtQuick
import PiDeck

// What the graphics hardware cannot do about the colours, see `Tint.qml`.
ShaderEffect {
    property real contrast: Tint.left("contrast")
    property real black: Tint.left("black")
    property real mid: Tint.left("mid")
    property real saturation: Tint.left("saturation")
    property real red: Tint.left("red")
    property real green: Tint.left("green")
    property real blue: Tint.left("blue")
    fragmentShader: "qrc:/shaders/tint.frag.qsb"
}
