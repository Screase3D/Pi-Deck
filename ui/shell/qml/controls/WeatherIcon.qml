import QtQuick
import PiDeck

// A sign for a code of the weather service.
Glyph {
    property int code: 0
    property bool day: true
    readonly property string kind: Weather.sign(code)

    name: kind === "clear" ? (day ? "sun" : "moon") : kind === "cloudy" && !day ? "weather-cloud" : "weather-" + kind
    Accessible.role: Accessible.Graphic
    Accessible.name: Fmt.weather(code)
}
