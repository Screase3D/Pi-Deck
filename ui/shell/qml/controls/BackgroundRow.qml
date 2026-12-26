import QtQuick
import PiDeck

// The pictures to choose from, for the start page or the lock screen.
Panel {
    id: row

    property alias label: title.text
    property string current
    // Before all the others, such as `{ value: "", label: "…", sign: "=" }`.
    property var first: []
    signal picked(string value)
    signal pictureWanted

    height: 148
    DeckText { id: title; x: 14; y: 10; font.pixelSize: 15; font.weight: Font.Medium }
    ListView {
        anchors { left: parent.left; right: parent.right; margins: 2; bottom: parent.bottom; bottomMargin: 4 }
        height: 110
        leftMargin: 12
        rightMargin: 12
        clip: true
        orientation: ListView.Horizontal
        spacing: 10
        keyNavigationEnabled: false
        cacheBuffer: 2000
        model: row.first.concat([{ value: "add", label: qsTr("Own picture"), sign: "+" }])
            .concat(Pictures.own.map((name, i) => ({ value: "own:" + name, label: qsTr("Own %1").arg(Pictures.own.length - i), source: Pictures.url(name) })))
            .concat(Scenes.all.map(s => ({ value: s.id, label: s.label, source: Scenes.source(s.id + "-small.jpg") })))
            .concat([{ value: Scenes.daily, label: qsTr("New every day"), sign: "1–" + Scenes.fitting(Theme.bright).length }, { value: Scenes.plain, label: qsTr("Without picture"), sign: "//" }])
        Component.onCompleted: positionViewAtIndex(Math.max(0, model.findIndex(e => e.value === row.current)), ListView.Contain)
        delegate: PictureTile {
            required property var modelData
            y: 6
            width: 156
            height: 98
            source: modelData.source ?? ""
            label: modelData.label
            sign: modelData.sign ?? ""
            selected: modelData.value === row.current
            onChosen: modelData.value === "add" ? row.pictureWanted() : row.picked(modelData.value)
        }
    }
}
