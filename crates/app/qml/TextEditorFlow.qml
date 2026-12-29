import QtQuick
import Mailbox
import Mailbox.Ui

// The text of a message in the person's own editor (Settings › Advanced › Text editor; artboard
// ExternalEditorStates). "Write in <editor>" (the More menu, Ctrl Shift E) opens the composer's
// text there; each save fills in the text, which is read only until the editor quits. The editor
// never sends: the person presses Send. A formatted text asks first, as plain text loses its
// formats. One draft has one editor; a composer that closes, sends or is discarded stops
// following it, and a pop out keeps following it in its window.
Item {
    id: root

    // The sessions' pure rules live in Mailbox's TextEditorFlowCore
    // (`crates/app-core/src/text_editor_flow.rs`). QML keeps the editor fields, popups, focus,
    // signals and the localized words.
    TextEditorFlowCore { id: coreObject }

    required property Item compose
    // Main's `advancedSettings`: textEditor, editorCommand, editorEveryMessage. Null: off.
    property QtObject settings: null
    readonly property bool on: settings?.textEditor === true
    readonly property string command: settings?.editorCommand ?? ""
    readonly property bool every: on && settings?.editorEveryMessage === true

    // The command's check (TextEditor.check): its name, or why it cannot run.
    property var check: ({})
    property int request: 0
    function refresh() { if (on) request = TextEditor.check(command) }
    onCommandChanged: refresh()
    onOnChanged: refresh()
    Component.onCompleted: refresh()
    // The editor's name in a sentence, and at its start.
    readonly property string name: check.name ? check.name : qsTr("your editor")
    readonly property string subject: check.name ? check.name : qsTr("Your editor")

    // The open editors by draft id: { status: writing | handedOff | notStarted, before, name,
    // subject, problem }. A new object at each change, so the composers' bindings follow it.
    property var sessions: ({})
    function sessionOf(draftId) {
        return JSON.parse(coreObject.sessionOf(JSON.stringify(sessions), draftId ? String(draftId) : ""))
    }
    function setSession(draftId, session) {
        sessions = JSON.parse(coreObject.setSession(JSON.stringify(sessions),
            draftId === undefined || draftId === null ? "" : String(draftId),
            session ? JSON.stringify(session) : "null"))
    }
    // A plain-text question waiting for its answer: { host, words }.
    property var asking: null

    // What a composer shows for its draft.
    function locked(state) {
        return coreObject.locked(JSON.stringify(sessions), JSON.stringify(state ?? null))
    }
    function sendReason(state) {
        const reason = JSON.parse(coreObject.sendReason(JSON.stringify(sessions), JSON.stringify(state ?? null)))
        if (reason.kind === "pressDone") return qsTr("Press Done first")
        if (reason.kind === "quit") return qsTr("Quit %1 first").arg(reason.name)
        return ""
    }
    function notice(state) {
        const shown = JSON.parse(coreObject.notice(JSON.stringify(sessions), JSON.stringify(state ?? null)))
        if (shown.kind === "problem") return shown.problem
        if (shown.kind === "handedOff")
            return qsTr("%1 runs in its own window. Each save fills in this message. Press Done when you finish.").arg(shown.subject)
        if (shown.kind === "writing")
            return qsTr("Writing in %1. Each save fills in this message. Nothing is sent until you press Send.").arg(shown.name)
        return ""
    }
    function noticeTone(state) {
        return coreObject.noticeTone(JSON.stringify(sessions), JSON.stringify(state ?? null))
    }
    function noticeIcon(state) {
        return coreObject.noticeIcon(JSON.stringify(sessions), JSON.stringify(state ?? null))
    }
    function noticeAction(state) {
        const action = coreObject.noticeAction(JSON.stringify(sessions), JSON.stringify(state ?? null))
        if (action === "settings") return qsTr("Open settings")
        if (action === "done") return qsTr("Done")
        if (action === "editHere") return qsTr("Edit here instead")
        return ""
    }
    // Opens Settings › Advanced (the banner of an editor that did not start).
    signal settingsRequested()

    // The banner's action in composer `x`.
    function act(x) {
        const host = compose.hostOf(x)
        const state = compose.stateOf(host)
        const plan = JSON.parse(coreObject.actPlan(JSON.stringify(sessions), JSON.stringify(state ?? null)))
        if (plan.action === "none") return
        sessions = plan.sessions
        if (plan.action === "settings") {
            settingsRequested()
            return
        }
        TextEditor.stop(plan.draftId)
        if (plan.action === "focusSend") focusSend(host)
        else compose.editorOf(host).forceActiveFocus()
    }

    // "Write in <editor>" in composer `x`: a formatted text asks first.
    function requestIn(x) {
        if (!on) return
        const host = compose.hostOf(x)
        const state = compose.stateOf(host)
        if (!state) return
        const editor = compose.editorOf(host)
        const checkJson = JSON.stringify(check)
        const problem = problemText({ name: name, subject: subject }, checkJson)
        const plan = JSON.parse(coreObject.requestPlan(JSON.stringify(sessions), JSON.stringify(state ?? null),
            on, checkJson, name, subject, editor.plainText,
            editor.plainText ? "" : editor.format.html(),
            editor.plainText ? "[]" : JSON.stringify(editor.format.imageIds()), problem))
        if (plan.action === "none") return
        if (plan.action === "notStarted") {
            sessions = plan.sessions
            return
        }
        if (plan.action === "askPlain") {
            const words = lossWords(plan.loss)
            asking = { host, words }
            compose.popupsOf(host).askPlain(compose.formOf(host).moreButton)
            return
        }
        if (plan.action === "setPlain") compose.setPlainText(host, true)
        start(host)
    }
    // The plain-text question's answer.
    function answer(proceed) {
        const ask = asking
        asking = null
        const hasState = ask ? !!compose.stateOf(ask.host) : false
        if (!coreObject.answerProceed(proceed, !!ask, hasState)) return
        compose.setPlainText(ask.host, true)
        start(ask.host)
    }
    // What plain text takes from the editor's text, in words ("bold text, 1 link and 1 image"),
    // or "" when nothing.
    function lossOf(editor, state) {
        const loss = JSON.parse(coreObject.loss(editor.format.html(), JSON.stringify(editor.format.imageIds()),
            JSON.stringify(state ?? null)))
        return lossWords(loss)
    }
    function lossWords(loss) {
        const adjectives = { bold: qsTr("bold"), italic: qsTr("italic"), underline: qsTr("underlined"),
                             strike: qsTr("struck-out"), code: qsTr("code") }
        const parts = []
        if (loss.marks.length) parts.push(qsTr("%1 text").arg(list(loss.marks.map(m => adjectives[m]))))
        if (loss.links === 1) parts.push(qsTr("1 link"))
        else if (loss.links > 1) parts.push(qsTr("%1 links").arg(loss.links))
        const images = loss.images ?? []
        if (images.length === 1) parts.push(images[0].name ? qsTr("the image %1").arg(images[0].name) : qsTr("1 image"))
        else if (images.length > 1) parts.push(qsTr("%1 images").arg(images.length))
        return list(parts)
    }
    function list(words) {
        return words.length < 2 ? words.join("") : qsTr("%1 and %2").arg(words.slice(0, -1).join(", ")).arg(words[words.length - 1])
    }

    function start(host) {
        const state = compose.stateOf(host)
        if (!state) return
        const text = compose.editorOf(host).content().text
        const plan = JSON.parse(coreObject.startPlan(JSON.stringify(sessions), JSON.stringify(state ?? null),
            text, name, subject))
        if (!plan.open) return
        sessions = plan.sessions
        TextEditor.open(plan.draftId, command, plan.text)
    }
    // "Write every message in <editor>": a new composition opens there once it shows.
    function openNew(draftId) {
        if (!every) return
        const host = compose.hostWhere(s => s.draftId === draftId)
        if (host) requestIn(host)
    }

    function focusSend(host) {
        const button = compose.formOf(host)?.sendButton?.sendButton
        // A keyboard reason: Send shows its focus ring, so the person sees where to press.
        if (button) button.forceActiveFocus(Qt.TabFocusReason)
    }
    // Why the editor did not start, from `ended`'s detail (a check's problem, or a reason).
    function problemText(s, detail) {
        const problem = JSON.parse(coreObject.problem(JSON.stringify(s ?? null), String(detail ?? "")))
        if (problem.kind === "notFound")
            return qsTr("Mailbox could not start “%1”: it is not on this computer. Check the editor in Settings › Advanced.").arg(problem.program)
        if (problem.kind === "noWait")
            return qsTr("%1 closes at once, so Mailbox cannot tell when you are done. Check the editor in Settings › Advanced.").arg(problem.subject)
        if (problem.kind === "noTerminal")
            return qsTr("%1 runs in a terminal, and Mailbox found none. Check the editor in Settings › Advanced.").arg(problem.subject)
        if (problem.kind === "empty")
            return qsTr("Mailbox has no editor to open. Choose one in Settings › Advanced.")
        if (problem.kind === "unreadable")
            return qsTr("Mailbox could not read the editor command. Check its quotes in Settings › Advanced.")
        return qsTr("Mailbox could not start %1. Check the editor in Settings › Advanced.").arg(problem.name)
    }

    // A composer that holds no draft any more stops following its editor.
    function sweep() {
        const live = []
        for (const host of compose.hosts()) {
            const state = compose.stateOf(host)
            if (state) live.push(state.draftId)
        }
        const plan = JSON.parse(coreObject.sweepPlan(JSON.stringify(sessions), JSON.stringify(live)))
        for (const id of plan.stop) TextEditor.stop(id)
        if (plan.changed) sessions = plan.sessions
    }
    Connections {
        target: root.compose
        function onSheetStateChanged() { Qt.callLater(root.sweep) }
        function onReplyStateChanged() { Qt.callLater(root.sweep) }
        function onWindowsChanged() { Qt.callLater(root.sweep) }
    }

    Connections {
        target: TextEditor
        function onChecked(request, json) {
            if (request === root.request) root.check = JSON.parse(json)
        }
        function onSaved(draft, text) {
            const host = root.compose.hostWhere(s => s.draftId === draft)
            if (!host || !root.sessionOf(draft)) return
            const editor = root.compose.editorOf(host)
            if (!coreObject.savedLoad(JSON.stringify(root.sessions), draft, editor.content().text, text)) return
            editor.load("", text)
            editor.cursorPosition = editor.length
        }
        function onHandedOff(draft) {
            const plan = JSON.parse(coreObject.handedOff(JSON.stringify(root.sessions), draft))
            if (plan.changed) root.sessions = plan.sessions
        }
        function onEnded(draft, outcome, detail) {
            const session = root.sessionOf(draft)
            if (!session) return
            const host = root.compose.hostWhere(s => s.draftId === draft)
            const problem = outcome === "notStarted" ? root.problemText(session, detail) : ""
            const plan = JSON.parse(coreObject.endedPlan(JSON.stringify(root.sessions), draft, outcome, !!host, problem))
            if (plan.action === "missing") return
            root.sessions = plan.sessions
            if (plan.action === "notStarted" || plan.action === "none") return
            if (plan.action === "done") {
                root.focusSend(host)
            } else if (plan.action === "failed") {
                const editor = root.compose.editorOf(host)
                editor.load("", plan.before)
                editor.cursorPosition = editor.length
                root.compose.showToast({ message: qsTr("%1 quit with an error, so Mailbox kept the message as it was").arg(plan.subject), icon: "undo" },
                                    null, root.compose.slotOf(host))
            } else if (plan.action === "tooLarge") {
                root.compose.notify(qsTr("The file is too large for a message, so Mailbox kept the last text that fit"), root.compose.slotOf(host))
            }
        }
    }
}
