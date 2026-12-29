import QtQuick
import QtQuick.Layouts
import Mailbox
import Mailbox.Ui

// Settings › Advanced › Text editor (artboard Settings2Editor): "Write in my own editor"; while on,
// the editor's command with its check and a Test, and "Write every message in <editor>". The
// status line under the command says what Mailbox runs, or what is wrong with it.
SettingGroup {
    id: root
    objectName: "textEditorSettings"

    SettingsMiscCore { id: core }

    // Main's `advancedSettings`: textEditor, editorCommand, editorEveryMessage.
    required property QtObject advanced

    // The check of the command in the field (TextEditor.check).
    property var check: ({})
    property int request: 0
    // The last Test's result for this command: { tone: ok | danger, text }, or null.
    property var tested: null
    property bool testing: false
    readonly property string testDraft: "settings-test"

    readonly property string name: check.name ? check.name : qsTr("your editor")
    readonly property string command: field.text.trim()

    function refresh() {
        const plan = JSON.parse(core.textEditorRefresh(root.advanced.textEditor, field.text))
        if (plan.check) request = TextEditor.check(plan.command)
    }
    // "<Name>" or "<Name>, in <terminal>".
    function where(c) {
        const plan = JSON.parse(core.textEditorWhere(JSON.stringify(c ?? null)))
        switch (plan.kind) {
        case "yourTerminal": return qsTr("%1, in your terminal").arg(plan.name)
        case "terminal": return qsTr("%1, in %2").arg(plan.name).arg(plan.terminal)
        }
        return plan.name
    }
    function problemText(c) {
        const plan = JSON.parse(core.textEditorProblemKind(JSON.stringify(c ?? null)))
        switch (plan.kind) {
        case "notFound": return qsTr("Mailbox could not find %1 on this computer. Type a command such as nvim or gedit.").arg(plan.program)
        case "noWait": return qsTr("%1 closes at once, so Mailbox cannot tell when you are done. Add its wait flag: %2.").arg(plan.name).arg(plan.fix)
        case "noTerminal": return qsTr("%1 runs in a terminal, and Mailbox found none. Install one, or set $TERMINAL.").arg(plan.name)
        case "unreadable": return qsTr("Mailbox could not read this command. Check its quotes.")
        case "empty": return qsTr("Type the command of your editor, such as nvim or gedit.")
        }
        return ""
    }
    // The status line: { tone: ok | info | danger, text }.
    readonly property var status: {
        if (tested) return tested
        const plan = JSON.parse(core.textEditorStatus(JSON.stringify(check ?? null)))
        switch (plan.kind) {
        case "problem": return { tone: plan.tone, text: problemText(check) }
        case "fromEnv": return { tone: plan.tone, text: qsTr("Empty: Mailbox uses %1: %2.").arg(plan.fromEnv).arg(where(check)) }
        case "name": return { tone: plan.tone, text: plan.name }
        case "yourTerminal": return { tone: plan.tone, text: where(check) }
        case "defaultTerminal": return { tone: plan.tone, text: qsTr("%1 (your default terminal)").arg(where(check)) }
        }
        return { tone: plan.tone, text: "" }
    }

    function test() {
        tested = null
        testing = true
        TextEditor.open(testDraft, command, qsTr("This is a test from Mailbox. Close the editor to end it.\n"))
    }
    Component.onDestruction: if (testing) TextEditor.stop(testDraft)
    onVisibleChanged: if (visible) refresh()
    Component.onCompleted: refresh()

    Timer {
        id: debounce
        interval: 300
        onTriggered: {
            root.advanced.editorCommand = root.command
            root.refresh()
        }
    }
    Connections {
        target: TextEditor
        function onChecked(request, json) {
            if (request === root.request) root.check = JSON.parse(json)
        }
        function onHandedOff(draft) {
            if (!core.textEditorTestHandedOff(draft, root.testDraft)) return
            TextEditor.stop(root.testDraft)
            root.testing = false
            root.tested = { tone: "danger", text: qsTr("%1 closed at once, so Mailbox cannot tell when you are done. Add its wait flag.").arg(root.name) }
        }
        function onEnded(draft, outcome, detail) {
            const plan = JSON.parse(core.textEditorTestEnded(draft, root.testDraft, outcome, detail, JSON.stringify(root.check ?? null), root.name))
            if (!plan.apply) return
            root.testing = false
            if (plan.kind === "failed") {
                root.tested = { tone: "danger", text: qsTr("%1 closed with an error (status %2).").arg(root.name).arg(plan.detail) }
            } else if (plan.kind === "problem") {
                root.tested = { tone: "danger", text: root.problemText(plan.problem) || qsTr("Mailbox could not start %1.").arg(root.name) }
            } else if (plan.kind === "fallback") {
                root.tested = { tone: "danger", text: qsTr("Mailbox could not start %1.").arg(root.name) }
            } else if (plan.kind === "okTerminal") {
                root.tested = { tone: "ok", text: qsTr("%1 opened in %2 and closed. It works.").arg(root.name).arg(plan.terminal === "your terminal" ? qsTr("your terminal") : plan.terminal) }
            } else if (plan.kind === "okYourTerminal") {
                root.tested = { tone: "ok", text: qsTr("%1 opened in %2 and closed. It works.").arg(root.name).arg(qsTr("your terminal")) }
            } else {
                root.tested = { tone: "ok", text: qsTr("%1 opened and closed. It works.").arg(root.name) }
            }
        }
    }

    title: qsTr("Text editor")
    SettingCard {
        SettingRow {
            title: qsTr("Write in my own editor")
            description: qsTr("Write the text of a message in your own editor, such as Vim, Emacs or gedit. Each save fills in the message here. You always send it yourself.")
            Switch {
                objectName: "textEditorSwitch"
                text: qsTr("Write in my own editor")
                hideLabel: true
                checked: root.advanced.textEditor
                onToggled: {
                    root.advanced.textEditor = checked
                    root.refresh()
                }
            }
        }
        SettingRow {
            visible: root.advanced.textEditor
            title: qsTr("Editor")
            description: qsTr("The command that opens a file, as git’s editor setting. Mailbox adds the file at the end, and opens editors such as Vim and Nano in your terminal.")
            details: RowLayout {
                objectName: "editorStatus"
                visible: root.status.text !== ""
                Layout.fillWidth: true
                spacing: 6
                Icon {
                    Layout.alignment: Qt.AlignTop
                    Layout.topMargin: 1
                    name: root.status.tone === "danger" ? "alert" : root.status.tone === "info" ? "info" : "check"
                    size: 14
                    color: root.status.tone === "danger" ? Theme.danger : root.status.tone === "ok" ? Theme.success : Theme.fgMuted
                }
                Label {
                    objectName: "editorStatusText"
                    Layout.fillWidth: true
                    Layout.maximumWidth: 540
                    style: Theme.text.caption
                    color: root.status.tone === "danger" ? Theme.danger : Theme.fgMuted
                    wrapMode: Text.WordWrap
                    text: root.status.text
                    Accessible.role: root.status.tone === "danger" ? Accessible.AlertMessage : Accessible.StaticText
                    Accessible.name: text
                }
            }
            TextField {
                id: field
                objectName: "editorCommandField"
                Layout.preferredWidth: Theme.px(240)
                label: qsTr("Editor")
                hideLabel: true
                text: root.advanced.editorCommand
                placeholderText: root.check.envCommand ? qsTr("%1, from %2").arg(root.check.envCommand).arg(root.check.fromEnv || "$EDITOR") : qsTr("nvim")
                invalid: root.status.tone === "danger"
                Connections {
                    target: field.input
                    function onTextEdited() {
                        root.tested = null
                        debounce.restart()
                    }
                }
            }
            Button {
                objectName: "editorTestButton"
                size: "sm"
                variant: "secondary"
                text: qsTr("Test")
                enabled: root.check.ok === true && !debounce.running
                loading: root.testing
                loadingLabel: qsTr("Testing…")
                onClicked: root.test()
            }
        }
        SettingRow {
            visible: root.advanced.textEditor
            title: qsTr("Write every message in %1").arg(root.name)
            description: qsTr("New messages and replies open in %1 first. Ctrl Shift E opens one message in it.").arg(root.name)
            Switch {
                objectName: "editorEverySwitch"
                text: qsTr("Write every message in %1").arg(root.name)
                hideLabel: true
                checked: root.advanced.editorEveryMessage
                onToggled: root.advanced.editorEveryMessage = checked
            }
        }
    }
}
