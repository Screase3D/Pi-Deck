import QtQuick
import PiDeck

Item {
    id: page

    // Set by the host while this page is the open one.
    property bool shown: false
    signal openRequested(string id)
    signal confirmRequested(string title, string text, string action, var callback)
    signal offerRequested(string title, string text, string action, var callback)

    readonly property var hints: [
        { key: "Enter", label: qsTr("Choose") },
        { key: "Esc", label: qsTr("Back") }
    ]
    readonly property var report: Daemon.assistant.report ?? ({ time: 0, findings: [] })
    readonly property var findings: report.findings
    readonly property string note: report.time ? qsTr("Checked at %1").arg(Fmt.moment(report.time)) : ""
    readonly property Item entry: all

    onShownChanged: if (shown && !report.time && Daemon.connected) Daemon.checkHealth()

    function fix(finding: var): void {
        const remedy = finding.remedy;
        const words = Fmt.finding(finding);
        if (remedy.do === "try-boot")
            confirmRequested(qsTr("Restart with %1?").arg(Fmt.boot(remedy.config)),
                qsTr("The new values only count for one start. Afterwards you decide whether they stay."), qsTr("Trial start"), () => Daemon.carryOut(remedy));
        else
            offerRequested(words.title, Fmt.request(remedy) + ". " + (remedy.do === "set" ? qsTr("The history takes it back.") : ""),
                qsTr("Fix it"), () => Daemon.carryOut(remedy));
    }

    Panel {
        id: main
        anchors { left: parent.left; leftMargin: Theme.margin; right: side.left; rightMargin: Theme.gap; top: parent.top; topMargin: 68 }
        height: 422
        Heading {
            x: 16; y: 14
            text: Daemon.checking && !page.report.time ? qsTr("Looking …")
                : page.findings.length === 0 ? qsTr("Everything is fine") : page.findings.length === 1 ? qsTr("One thing found") : qsTr("%1 things found").arg(page.findings.length)
        }
        ListView {
            id: list
            anchors { fill: parent; topMargin: 52; leftMargin: 16; rightMargin: 16; bottomMargin: 8 }
            clip: true
            keyNavigationEnabled: false
            model: page.findings
            delegate: Item {
                id: row
                required property var modelData
                readonly property var words: Fmt.finding(modelData)
                width: list.width
                height: 72
                Rectangle { width: parent.width; height: 1; color: Theme.line }
                Rectangle {
                    x: 6
                    anchors.verticalCenter: parent.verticalCenter
                    width: 8; height: 34
                    color: row.modelData.severity === "problem" ? Theme.error : row.modelData.severity === "warning" ? Theme.accentLight : Theme.cool
                    antialiasing: true
                    transform: Matrix4x4 { matrix: Qt.matrix4x4(1, -0.36, 0, 6, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1) }
                }
                Column {
                    anchors { left: parent.left; leftMargin: 34; right: button.visible ? button.left : parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                    spacing: 3
                    DeckText { width: parent.width; text: row.words.title; font.weight: Font.DemiBold }
                    DeckText { width: parent.width; text: row.words.detail; color: Theme.quiet; font.pixelSize: 14 }
                }
                DeckButton {
                    id: button
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    visible: !!row.modelData.remedy
                    enabled: !Daemon.checking
                    text: row.modelData.remedy?.do === "try-boot" ? qsTr("Try it") : qsTr("Fix it")
                    onClicked: page.fix(row.modelData)
                }
            }
        }
        DeckText {
            anchors.centerIn: parent
            visible: page.findings.length === 0 && page.report.time > 0
            text: page.report.startup_s ? qsTr("The deck was ready %1 s after switching on.").arg(Math.round(page.report.startup_s)) : qsTr("Nothing to fix.")
            color: Theme.quiet
        }
    }
    Panel {
        id: side
        anchors { right: parent.right; rightMargin: Theme.margin; top: main.top }
        width: 316
        height: 422
        Column {
            x: 16; y: 14
            width: parent.width - 32
            spacing: 8
            Heading { text: qsTr("The AI may"); height: 28 }
            Repeater {
                model: [
                    { value: "read", label: qsTr("Only look and explain") },
                    { value: "ask", label: qsTr("Ask before changes") },
                    { value: "auto", label: qsTr("Fix small things itself") },
                    { value: "off", label: qsTr("Nothing") }
                ]
                DeckButton {
                    required property var modelData
                    width: parent.width
                    text: modelData.label
                    enabled: Daemon.connected
                    selected: Daemon.assistant.level === modelData.value
                    Accessible.role: Accessible.RadioButton
                    onClicked: Daemon.change("assistant", modelData.value)
                }
            }
        }
        DeckText {
            anchors { left: parent.left; right: parent.right; bottom: all.top; margins: 16 }
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            color: Theme.quiet
            font.pixelSize: 14
            lineHeight: 1.2
            text: Daemon.assistant.level === "auto" ? qsTr("Small means: can be taken back, needs no restart, never raises the clock.")
                : qsTr("The check itself runs on the deck, without any AI.")
        }
        DeckButton {
            id: all
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
            height: 52
            primary: true
            enabled: Daemon.connected && !Daemon.checking
            text: Daemon.checking ? qsTr("Looking …") : qsTr("Check everything")
            onClicked: Daemon.checkHealth()
        }
    }
}
