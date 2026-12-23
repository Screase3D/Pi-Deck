pragma Singleton
import QtQuick

// Backgrounds of the start page. They are drawn for 1024 × 410, see
// docs/design/hintergruende. Parts in front move when the choice changes:
// `dx` and `dy` say how far, `tilt` by how many degrees.
QtObject {
    id: scenes

    readonly property var all: [
        { id: "sea", label: qsTr("Sea"), parts: [
            { name: "boat", x: 464, y: 60.7, width: 189.3, height: 204, dx: 0, dy: 5, tilt: 2.2 },
            { name: "waves", x: -40, y: 277.3, width: 1104, height: 132.7, dx: 14, dy: 0, tilt: 0 }] },
        { id: "mountains", label: qsTr("Mountains"), parts: [
            { name: "trees", x: -40, y: 262, width: 1104, height: 160, dx: 18, dy: 0, tilt: 0 }] },
        { id: "city", label: qsTr("City"), parts: [
            { name: "houses", x: -40, y: 250, width: 1104, height: 170, dx: 18, dy: 0, tilt: 0 }] },
        { id: "desert", label: qsTr("Desert"), parts: [
            { name: "sand", x: -40, y: 246, width: 1104, height: 176, dx: 18, dy: 0, tilt: 0 }] },
        { id: "space", label: qsTr("Space"), parts: [
            { name: "ground", x: -40, y: 292, width: 1104, height: 130, dx: 14, dy: 0, tilt: 0 },
            { name: "rocket", x: 432, y: 150, width: 130, height: 150, dx: 16, dy: -13, tilt: 3 }] },
        { id: "aurora", label: qsTr("Northern lights"), parts: [
            { name: "shore", x: -40, y: 250, width: 1104, height: 172, dx: 18, dy: 0, tilt: 0 }] },
        { id: "board", label: qsTr("Circuit board"), parts: [
            { name: "lit", x: 0, y: 0, width: 1024, height: 410, dx: 0, dy: 0, tilt: 0, glow: true }] }
    ]
    // Another one every day.
    readonly property string daily: "daily"
    readonly property string plain: "plain"

    function source(name: string): string { return "qrc:/images/" + name; }
    // Entry for what was chosen. Own pictures have `own`, no picture is empty.
    function find(choice: string, day: int): var {
        if (choice === plain)
            return {};
        if (choice.startsWith("own:"))
            return { own: choice.slice(4) };
        return all.find(s => s.id === choice) ?? (choice === daily ? all[day % all.length] : all[0]);
    }
}
