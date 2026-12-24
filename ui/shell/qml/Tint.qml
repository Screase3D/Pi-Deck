pragma Singleton
import QtQuick

// Makes up for screens that show colours pale. The compositor does it for
// everything on the screen as far as the graphics hardware can. The rest
// happens in `shaders/tint.frag`, but only for Pi-Deck itself.
QtObject {
    id: tint

    // Shows the picture as the screen has it, to compare.
    property bool off: false
    // These are set by `OnTop.qml`.
    property var chosen: plain
    property real level: 1
    property var means: ({})
    readonly property bool curves: means.curves ?? true
    readonly property bool matrix: means.matrix ?? true

    // In percent, as in the settings.
    readonly property var plain: ({ saturation: 100, contrast: 0, black: 0, mid: 0, red: 100, green: 100, blue: 100 })
    readonly property var presets: [
        { value: "plain", label: qsTr("As it is"), tint: plain },
        { value: "strong", label: qsTr("Rich"), tint: { saturation: 118, contrast: 30, black: 3, mid: -10, red: 100, green: 100, blue: 100 } },
        { value: "stronger", label: qsTr("Very rich"), tint: { saturation: 136, contrast: 55, black: 6, mid: -20, red: 100, green: 100, blue: 100 } }
    ]
    readonly property string preset: presets.find(p => Object.keys(p.tint).every(k => p.tint[k] === chosen[k]))?.value ?? ""
    readonly property var now: off ? plain : chosen

    // For the helper, as shares.
    readonly property var colours: {
        const all = { level: level };
        for (const [name, value] of Object.entries(now))
            all[name] = value / 100;
        return all;
    }
    // What is left for the shader.
    function left(name: string): real {
        const done = name === "saturation" ? matrix : ["red", "green", "blue"].includes(name) ? curves || matrix : curves;
        return (done ? plain[name] : now[name]) / 100;
    }
    readonly property bool painting: Object.keys(plain).some(name => left(name) !== plain[name] / 100)
}
