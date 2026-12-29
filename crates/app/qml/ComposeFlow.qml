import QtCore
import QtQuick
import QtQuick.Layouts
import QtQuick.Dialogs as Desktop
import Mailbox
import Mailbox.Ui

// Compose, reply and forward (artboards Compose, Comfortable,
// Offline, SendFailed, ReplyUnder). C opens the ComposeSheet; R, Shift R and F open the InlineReply
// in the message they answer: one box per thread, which moves when another message is
// answered. Esc leaves a draft line in that message. Ctrl Enter sends into the Outbox: the toast counts the undo
// window down, and Undo (Z) takes the message back into its composer. Esc closes and keeps the
// text in the local draft store. A refused send shows a toast with
// the reason and "Edit draft". Closing the window while mail waits in the Outbox asks first.
// Pop out (Ctrl Shift Enter) moves the sheet's or the reply's composition into a ComposeWindow of
// its own; any number of them stay open beside the sheet and the reply, each with its own draft.
// A window shows its composition's toasts itself: after a send it stays, disabled, with "Sending…
// Undo" until the message leaves or Undo brings it back there. The sheet and the reply use the
// app's toast. Each send is a record in `sends` (SendTracker), which follows what the engine says
// of it; the toasts show its phases (docs/adr/0028).
// A reply's quote and a forward's message wait folded under the text ("•••"); unfolded, they are
// the person's text. Image files pasted or dropped on the text go in it, as parts of the mail.
Item {
    id: flow

    // The flow's pure rules live in Mailbox's ComposeFlowCore
    // (`crates/app-core/src/compose_flow.rs`). QML keeps the editors, windows, popups, timers,
    // animations, signals and localized text.
    ComposeFlowCore { id: coreObject }

    // The newest Message of the open thread (-1: none) and its Account's address.
    property bool menusOpen: false
    property bool workspaceActive: true
    property bool sheetSuspended: false
    property Item suspendedFocus
    function suspendWorkspace() {
        const hasWork = !!(sheetState || replyState || windows.length)
        const flushOk = hasWork ? flushDrafts(false) : true
        const plan = JSON.parse(coreObject.workspaceSuspendPlan(hasWork, flushOk, sheet.visible, !!sheetState))
        if (!plan.proceed) return false
        if (plan.closeSheet) {
            suspendedFocus = Window.window?.activeFocusItem
            sheetSuspended = true
            sheet.close()
        }
        return true
    }
    function restoreWorkspace() {
        const plan = JSON.parse(coreObject.workspaceRestorePlan(sheetSuspended, !!sheetState))
        if (!plan.restore) return false
        sheetSuspended = false
        if (!plan.openSheet) return false
        sheet.open()
        if (suspendedFocus && suspendedFocus.visible && suspendedFocus.enabled)
            suspendedFocus.forceActiveFocus()
        suspendedFocus = null
        return true
    }
    property real message: -1
    property real threadId: -1
    property string threadAccount
    // The ids of the open thread's Messages: a reply to one of them opens in the reader.
    property var threadMessages: []
    // The Message that R, Shift R and F answer: the focused one, else the newest.
    property var keyTarget: () => flow.message
    // A Message's sender's first name ("Reply moved to Lina’s message"), and its sender and date
    // for the forwarded block.
    property var senderName: id => ""
    // Why message `id` cannot be forwarded now ("" when it can), such as its body not here offline.
    property var forwardBlocked: id => ""
    property var forwardedOf: id => ""
    // The box closed (Esc, Send, Discard): focus goes back to that Message's Reply button.
    signal replyLeft(real message)
    // The reader's InlineReply, which this item fills and sends.
    required property InlineReply replyEditor
    // The app's one toast.
    required property Toast toast
    // The sends' motion (SendStage): the fold into the pill, the countdown, the unfold. A flow
    // with none lets each composition go at its ack.
    property Item stage: null
    // The window whose close waits for the Outbox (a test sets a stand-in).
    property var window: Window.window
    property bool windowHandlesClose: false
    // An Account is offline: the quit warning says when the mail leaves.
    property bool offline: false

    readonly property var accounts: JSON.parse(MailService.accountsJson)
    // Every address to send from: each account's own address, then its aliases, as
    // { account, tone, address, name, own, signature } (`addresses` in accountsJson).
    readonly property var senders: JSON.parse(coreObject.senders(JSON.stringify(accounts)))
    function sameAddress(a, b) { return coreObject.sameAddress(String(a ?? ""), String(b ?? "")) }
    // The sender of `state`: its chosen address in its account, else that account's own address.
    function senderOf(state) {
        return JSON.parse(coreObject.senderOf(JSON.stringify(state ?? null), JSON.stringify(accounts)))
    }
    // The sender with `address` (the From pickers, the last From of a new message).
    function senderAt(address) {
        return JSON.parse(coreObject.senderAt(String(address ?? ""), JSON.stringify(accounts)))
    }
    function withAvailableSender(state) {
        return JSON.parse(coreObject.withAvailableSender(JSON.stringify(state ?? null), JSON.stringify(accounts)))
    }
    onAccountsChanged: {
        refreshSignatures()
        if (sheetState) sheetState = withAvailableSender(sheetState)
        for (const w of windows) w.state = withAvailableSender(w.state)
        if (replyState && coreObject.stateAccountMissing(JSON.stringify(replyState), JSON.stringify(accounts))) {
            const state = withAvailableSender(replyFields(false))
            replyWriter.stop()
            replyState = null
            show(state, true)
        }
    }
    required property var outbox
    // Outbox Messages that have not left: queued or sending, and the sends on their way to the
    // Outbox. A failed one waits for an edit.
    readonly property var outboxCounts: JSON.parse(coreObject.outboxCounts(JSON.stringify(outbox), sends.unackedWaiting))
    readonly property int waiting: outboxCounts.waiting
    readonly property int failedCount: outboxCounts.failed
    readonly property alias sheet: sheet
    readonly property alias quitDialog: quitDialog
    readonly property bool replying: replyState !== null
    readonly property real replyMessage: replyState ? replyState.message : -1
    // With no list (a test, a single Message), the newest Message is the thread. Your own message on
    // its way is in the thread under its pending id, and under its copy's once that synced.
    readonly property string sendFactsJson: JSON.stringify((sends.records ?? []).map(r => ({
        outbox: r.outbox ?? -1, copyId: r.copyId ?? -1, seenCopy: r.seenCopy ?? -1, draftId: r.draftId ?? ""
    })))
    function inThread(id) {
        return coreObject.inThread(id, threadMessages.length ? -1 : flow.message, JSON.stringify(flow.threadMessages), sendFactsJson)
    }
    // Your own message's copy synced: the compositions that answer or forward it take the copy's
    // id, which stays after the send's preview goes, and their drafts are saved with it.
    function remapMessage(pendingId, copyId) {
        const moved = state => Object.assign({}, state, { message: copyId })
        for (const host of hosts()) {
            if (stateOf(host)?.message !== pendingId) continue
            setState(host, moved(fieldsOf(host, false)))
            writerOf(host).edit()
        }
        if (closedReply?.message === pendingId) {
            closedReply = moved(closedReply)
            submit(closedReply, false)
        }
        for (const id of Object.keys(writes))
            if (writes[id].state.message === pendingId) writes[id] = { state: moved(writes[id].state), remove: writes[id].remove }
    }
    Connections {
        target: flow.sends
        function onCopyFound(pendingId, copyId) { flow.remapMessage(pendingId, copyId) }
    }
    // Try again on a card's note: the send goes now, or a submission that the account blocks is
    // asked again.
    function retrySend(outbox) {
        const r = sends.recordOf(outbox)
        if (coreObject.retrySendKind(JSON.stringify({ phase: r?.phase ?? "" })) === "blocked") MailService.retryBlocked(r.account)
        else Composer.retry(outbox)
    }
    // A reply draft of this thread after Esc: a 40 px line in its Message ({ message, to, text,
    // mode }). The local one has the whole state; a saved one opens from the draft store.
    property var closedReply: null
    // The saved drafts' summaries: { id, account, updated, kind, message, thread, snippet, to }.
    readonly property var drafts: JSON.parse(Composer.draftsJson)
    function savedDraft(id) {
        return JSON.parse(coreObject.savedDraft(id == null ? "" : String(id), JSON.stringify(drafts)))
    }
    readonly property var storedReply: JSON.parse(coreObject.storedReply(replying,
        JSON.stringify(drafts), JSON.stringify(threadMessages), JSON.stringify(windows.map(w => w.state)),
        sendFactsJson, threadMessages.length ? -1 : message))
    // `saved`: when it was saved (Unix seconds), 0 before its first save.
    readonly property var replyLine: JSON.parse(coreObject.replyLine(replying,
        JSON.stringify(closedReply), JSON.stringify(storedReply), JSON.stringify(drafts),
        JSON.stringify(threadMessages), sendFactsJson, threadMessages.length ? -1 : message))
    // The local drafts that this thread shows as their own line or box (or a window holds): a
    // server copy of one of them is not shown again as a card (artboard ThreadDraft).
    readonly property var shownDraftKeys: JSON.parse(coreObject.shownDraftKeys(
        JSON.stringify(drafts), JSON.stringify([replyState, sheetState, closedReply].concat(windows.map(w => w.state))),
        JSON.stringify(threadMessages), sendFactsJson, threadMessages.length ? -1 : message))
    // A message of the thread (view::MessageView) that is the server copy of such a draft.
    function coversDraft(m) {
        if (m?.draft !== true || !m?.draft_key) return false
        return coreObject.coversDraft(messageFacts(m), JSON.stringify(shownDraftKeys))
    }
    // The same for a thread in a window of its own, which has no draft line or box: only a draft
    // that a composer holds now is not shown there.
    function holdsDraft(m) {
        return coreObject.holdsDraft(messageFacts(m),
            JSON.stringify([replyState, sheetState].concat(windows.map(w => w.state))))
    }
    function messageFacts(m) {
        return JSON.stringify({ id: m?.id ?? -1, draft_key: m?.draft_key ?? "", draft: m?.draft === true })
    }
    // A draft card's Edit draft: its local draft, else the server draft (imported as a local one).
    // `inWindow`: the card is in a thread's own window, and the draft opens in a window too.
    function editDraftMessage(m, inWindow = false) {
        const plan = JSON.parse(coreObject.editDraftPlan(messageFacts(m), JSON.stringify(drafts), inWindow))
        if (plan.setAwaiting) awaiting = plan.awaiting
        if (plan.action === "resume") resumeDraft(plan.state.id)
        else Composer.openServerDraft(m.id)
    }
    // A draft card's Discard: it opens the draft out of sight and discards it, with the toast's
    // Undo, as Discard on a draft line does.
    function discardDraftMessage(m) {
        const plan = JSON.parse(coreObject.discardDraftMessagePlan(
            messageFacts(m), JSON.stringify(drafts), JSON.stringify(discarding)))
        if (plan.action === "discardSaved") discardSaved(plan.savedId)
        else if (plan.action === "openServer") {
            // Once: the answer to a second press would open the discarded draft again.
            discarding = discarding.concat([plan.markId])
            Composer.openServerDraft(m.id)
        }
    }
    // The drafts asked for only to be discarded: a draft's id, or a server draft's message id, as
    // Composer answers it (`asked`). Another draft or a new message can open before they come.
    property var discarding: []
    function discardSaved(id) {
        const plan = JSON.parse(coreObject.discardSavedPlan(
            String(id), JSON.stringify(discarding), !!windowOf(id)))
        if (plan.action !== "resume") return
        if (plan.mark) discarding = discarding.concat([id])
        resumeDraft(id)
    }
    // Whether `asked` came to be discarded; it is not expected any more.
    function takeDiscarding(asked) {
        const result = JSON.parse(coreObject.takeDiscarding(String(asked), JSON.stringify(discarding)))
        if (!result.found) return false
        discarding = result.remaining
        return true
    }
    function openLine() {
        const plan = JSON.parse(coreObject.openLinePlan(JSON.stringify(closedReply), JSON.stringify(storedReply),
            JSON.stringify(threadMessages), sendFactsJson, threadMessages.length ? -1 : message))
        if (plan.action === "showClosed") show(plan.state)
        else if (plan.action === "openStored") open(plan.kind, plan.message)
    }
    // Discard on the open reply box. A reply on its way to the Outbox stays with its send.
    function discardReply() {
        if (!coreObject.replyNotSubmitting(!!replyState, replyState ? sends.submitting(replyState.key) : false)) return
        const state = replyFields()
        replyState = null
        discard(state)
        replyLeft(state.message)
    }
    // Discards the saved draft `id`, wherever it is: in the reply box, on the closed line or stored.
    function discardDraft(id) {
        const target = coreObject.discardDraftTarget(id == null ? "" : String(id),
            replyState?.draftId ?? "", closedReply?.draftId ?? "")
        if (target === "reply") {
            discardReply()
        } else if (target === "closed") {
            const state = closedReply
            closedReply = null
            discard(state)
        } else {
            discardSaved(id)
        }
    }
    function discardLine() {
        const plan = JSON.parse(coreObject.discardLinePlan(JSON.stringify(closedReply), JSON.stringify(storedReply),
            JSON.stringify(threadMessages), sendFactsJson, threadMessages.length ? -1 : message))
        if (plan.action === "closed") {
            closedReply = null
            discard(plan.state)
        } else if (plan.action === "stored") {
            discardSaved(plan.id)
        }
    }
    readonly property bool inlineEditing: replying && (replyEditor.editor.activeFocus
        || replyEditor.recipientEditor.toInput.activeFocus || replyEditor.recipientEditor.ccInput.activeFocus
        || replyEditor.recipientEditor.bccInput.activeFocus)

    // The open compositions: { key, kind, account, message, recipients, replies, subject, text }.
    // `replies` holds a reply's recipients for "reply", "replyAll" and "replyList".
    property var sheetState: null
    property var replyState: null
    // The ComposeWindows that hold a composition (`state`), in the order they opened.
    property var windows: []

    // A composer that holds a composition: the sheet, the reply (`replyEditor`) or a ComposeWindow.
    // `true` and `false` name the reply and the sheet; a window's form names its window.
    function hostOf(x) {
        if (x === true) return replyEditor
        if (x === false) return sheet
        return windows.find(w => w === x || w.form === x) ?? x
    }
    function hosts() { return [sheet, replyEditor].concat(windows) }
    function stateOf(x) {
        const host = hostOf(x)
        return host === replyEditor ? replyState : host === sheet ? sheetState : host?.state ?? null
    }
    function setState(x, state) {
        const host = hostOf(x)
        if (host === replyEditor) replyState = state
        else if (host === sheet) sheetState = state
        else if (host) host.state = state
    }
    // The composer's controls: the sheet, the reply or a window's form.
    function formOf(x) {
        const host = hostOf(x)
        return host === replyEditor || host === sheet ? host : host?.form ?? null
    }
    function editorOf(x) {
        const host = hostOf(x)
        return host === replyEditor ? replyEditor.editor : formOf(host).bodyEditor
    }
    function writerOf(x) {
        const host = hostOf(x)
        return host === replyEditor ? replyWriter : host === sheet ? sheetWriter : host.writer
    }
    function fieldsOf(x, commit = true) {
        const host = hostOf(x)
        return host === replyEditor ? replyFields(commit) : formFields(formOf(host), stateOf(host), commit)
    }
    // The composer whose composition matches `test`, or null.
    function hostWhere(test) { return hosts().find(h => { const s = stateOf(h); return !!s && test(s) }) ?? null }
    function windowOf(draftId) {
        const index = coreObject.windowDraftIndex(JSON.stringify(windows.map(w => w.state?.draftId ?? "")),
            draftId == null ? "" : String(draftId))
        return index >= 0 ? windows[index] : null
    }
    // Assign revisions in UI event order, including discards and edits after Undo.
    property var versions: ({})
    property var writes: ({})
    property bool hydrating: false
    function revision(state) {
        return coreObject.revision(JSON.stringify(state ?? null), JSON.stringify(versions))
    }
    function submit(state, remove) {
        const plan = JSON.parse(coreObject.submitPlan(JSON.stringify(state ?? null), !!remove,
            JSON.stringify(versions), JSON.stringify(accounts)))
        if (plan.action === "none") return 0
        versions = plan.versions
        writes[state.draftId] = {state, remove}
        if (plan.action === "discard") Composer.discardDraft(state.draftId, plan.version)
        else Composer.saveDraft(state.draftId, JSON.stringify(state), plan.version)
        return plan.version
    }
    property var showDraftThread: null
    // Shows the reader when only the list shows.
    property var showOpenThread: null
    property var openingReply: null
    function resumeDraft(id) {
        openingReply = null
        // A draft open in a window shows there; it never opens twice.
        const win = windowOf(id)
        if (win) raiseWindow(win)
        else Composer.openDraft(id)
    }
    // `beside`: in a window of its own; the main window keeps its place.
    function openSaved(state, beside = false) {
        // A draft that answered your own message on its way answers its copy once that is known.
        const plan = JSON.parse(coreObject.openSavedPlan(JSON.stringify(state ?? null), !!beside, sendFactsJson, message))
        state = plan.state
        if (plan.action === "thread" && showDraftThread
                && showDraftThread(state.account, state.thread)) {
            openingReply = state
            replyLoadDeadline.restart()
            return
        }
        restored(state)
    }
    function finishOpeningReply() {
        if (!openingReply) return
        const state = openingReply
        openingReply = null
        replyLoadDeadline.stop()
        restored(state)
    }
    // An offline or missing original still allows editing the saved text in the sheet.
    Timer { id: replyLoadDeadline; interval: 1500; onTriggered: flow.finishOpeningReply() }
    function restored(state) {
        const plan = JSON.parse(coreObject.restoredPlan(JSON.stringify(state ?? null), nextKey++))
        state = plan.state
        if (plan.needsDraftId) state.draftId = Composer.newDraftId()
        show(state)
        return state
    }
    component DraftWriter: Timer {
        id: writer
        // The sheet, the reply or a ComposeWindow.
        required property var host
        readonly property bool inline: host === flow.replyEditor
        readonly property var state: inline ? flow.replyState : host === sheet ? flow.sheetState : host.state
        readonly property var fields: inline ? flow.replyEditor?.recipientEditor : host === sheet ? sheet.recipientEditor : host.form.recipientEditor
        readonly property var editor: inline ? flow.replyEditor?.editor : host === sheet ? sheet.bodyEditor : host.form.bodyEditor
        readonly property var button: inline ? flow.replyEditor?.sendButton : host === sheet ? sheet.sendButton : host.form.sendButton
        property string statusText: ""
        property bool failed: false
        property bool dirty: false
        interval: 750
        function edit() {
            if (!state || flow.hydrating || flow.sends.submitting(state.key)) return
            dirty = true
            statusText = ""
            failed = false
            // The first edit sets the deadline. Continuous typing cannot defer it.
            if (!running) start()
        }
        function reset(saved) {
            stop()
            dirty = false
            failed = false
            statusText = saved ? qsTr("Draft saved") : ""
        }
        function flush() {
            stop()
            if (!state || (!dirty && !failed)) return
            const snapshot = flow.fieldsOf(host, false)
            if (coreObject.stateAccountMissing(JSON.stringify(snapshot ?? null), JSON.stringify(flow.accounts))
                    && !flow.empty(snapshot)) return
            dirty = false
            failed = false
            flow.submit(snapshot, flow.empty(snapshot))
        }
        onTriggered: flush()
        property Connections bodyEvents: Connections { target: writer.editor; function onTextChanged() { writer.edit() } }
        property Connections toEvents: Connections { target: writer.fields?.toInput; function onTextChanged() { writer.edit() } }
        property Connections ccEvents: Connections { target: writer.fields?.ccInput; function onTextChanged() { writer.edit() } }
        property Connections bccEvents: Connections { target: writer.fields?.bccInput; function onTextChanged() { writer.edit() } }
        property Connections choiceEvents: Connections {
            target: writer.button
            function onRemindDaysChanged() { writer.edit() }
            function onRemindDateChanged() { writer.edit() }
            function onCancelOnReplyChanged() { writer.edit() }
        }
    }
    DraftWriter { id: sheetWriter; host: sheet }
    DraftWriter { id: replyWriter; host: flow.replyEditor }
    // A composition that leaves (sent, discarded, closed) takes its send choices with it.
    onSheetStateChanged: sheetState ? sheetWriter.edit() : sheet.sendButton.reset()
    onReplyStateChanged: replyState ? replyWriter.edit() : replyEditor?.sendButton.reset()
    function flushDrafts(reportError = true) {
        for (const host of [sheet].concat(windows)) {
            const state = stateOf(host)
            if (state && coreObject.stateAccountMissing(JSON.stringify(state), JSON.stringify(accounts))
                    && !empty(fieldsOf(host, false))) {
                if (reportError) notify(qsTr("Choose a From account to save this draft"), slotOf(host))
                if (host !== sheet) raiseWindow(host)
                return false
            }
        }
        for (const host of hosts()) writerOf(host).flush()
        const problem = Composer.flushDrafts()
        if (problem === "") return true
        if (reportError) notify(problem)
        return false
    }
    // The composition that waits for `started`.
    property var awaiting: null
    // Whether the draft that `asked` names (Composer.draftOpened) is the one that `awaiting` waits for.
    function awaits(asked) { return coreObject.awaits(JSON.stringify(awaiting ?? null), String(asked)) }
    property int nextKey: 1
    // A toast's "slot": the flow for the app's toast, or a compose window for its own. Each has
    // these properties.
    // The toast's action button, and what Z undoes while the toast shows (the last action only).
    property var toastAction: null
    property var undoAction: null
    // What Dismiss (or Esc) on the toast does besides closing it (`options.onDismiss`).
    property var toastDismiss: null
    // The Outbox Message that the toast is about, or -1.
    property real toastOutbox: -1
    // A confirmation that came while an error showed: it shows when the error closes (Toast README).
    // A toast that came while the last one closed waits for its exit too: a popup that closes
    // does not open again.
    property var waitingToast: null
    property bool toastClosing: false
    // The toast is a send's countdown (`pillShown`), or another toast took the place of one
    // (`pillCovered`): that countdown shows again when the other toast closes.
    property bool pillShown: false
    property bool pillCovered: false
    // The Outbox Message whose undo time a hovered or focused countdown toast holds, or -1.
    readonly property real pauseOutbox: {
        // `held` is the quit question's hold, not the pointer's or the focus's: never feed it back.
        const paused = slot => slot.toast && slot.toast.visible && slot.toast.counting && slot.toast.paused && !slot.toast.held
        if (visible && paused(flow)) return toastOutbox
        const win = windowPool.find(paused)
        return win ? win.toastOutbox : -1
    }
    // The sends of this run. The engine is called only for the person's own action: Undo and a
    // countdown held by the pointer, the focus or the quit question.
    readonly property alias sends: sends
    readonly property alias heldOutbox: sends.heldOutbox
    SendTracker {
        id: sends
        rows: flow.outbox
        // Read only while a send is on its way, or while the list shows one whose record went (its
        // copy can land in another thread): the states change with each sync phase.
        done: records.length || listSending !== "[]" ? JSON.parse(Composer.outboxDoneJson) : []
        accountStates: records.length ? JSON.parse(MailService.accountStatesJson) : []
        accounts: flow.accounts
        hoverOutbox: flow.pauseOutbox
        onUndoWanted: outbox => Composer.undo(outbox)
        onHoldWanted: (outbox, held) => Composer.setUndoHeld(outbox, held)
        // It left the Outbox elsewhere (the account went): its toast has nothing to undo any more.
        // A send that left keeps its Sent pill, which leaves by itself (SendPillMotion).
        onReleased: record => { if (record.phase !== "sent") flow.closeToastsAbout(record.outbox) }
    }
    // A held countdown must not stay frozen in the queue file for the next start.
    Component.onDestruction: {
        for (const id of sends.heldOutboxes()) Composer.setUndoHeld(id, false)
    }
    property bool noticesReady: false
    property var previousFailures: []
    property var pendingFailures: []
    Component.onCompleted: {
        Composer.setUndoWindow(undoSeconds())
        noticesReady = true
        refreshFailures()
    }
    readonly property bool canShowFailures: visible && !!Window.window && Window.window.visible
    onCanShowFailuresChanged: if (canShowFailures && noticesReady) {
        showNextFailure()
        // A failure or a queue of a send that waited for the window shows now (SendStage).
        if (stage) stage.soon()
    }
    // "Send now and quit": `sendingNow` until the Outbox has the mail due now, then quit when it
    // is empty. `quitting`: let the window close.
    property bool sendingNow: false
    property bool quitWhenSent: false
    property var failuresWhenQuitting: []
    property bool quitting: false
    property bool quitAfterDialog: false
    // The app must end: Main.qml quits; a test counts it.
    signal quitRequested()
    // The app is about to end: the host ends what still waits for a motion.
    signal leaving()

    // A new message sends from the Account used last (owner decision).
    MailboxSettings {
        id: settings
        location: AppInfo.settingsFile
        category: "compose"
        property string lastFrom
        // The formatting bar under each composer, as it was left.
        property bool sheetFormatBar: true
        property bool replyFormatBar: false
        // The spell check language (Spelling.choice): a code, "off", or "" for the system's.
        property string spelling
    }
    Binding { target: Spelling; property: "choice"; value: settings.spelling }
    // An import changed one of them (Main.qml).
    function showSetting(name, value) { if (name in settings) settings[name] = value }

    function newMessage(via = "button") { open("new", -1, "", null, "", via) }
    function newMessageTo(address, via = "message_card") {
        if (address) open("new", -1, address, null, "", via)
    }
    function reply(all) {
        const target = keyTarget()
        if (target !== -1) answer(all ? "replyAll" : "reply", target)
    }
    // Settings › Compose › Default reply: R is that reply and Shift R (`other`) the other one. A
    // message with nobody else to add gets Reply.
    property bool defaultReplyAll: false
    property var canReplyAllTo: id => true
    function replyByKey(other) {
        const target = keyTarget()
        const kind = coreObject.replyKeyKind(target, defaultReplyAll, !!other,
            target !== -1 && canReplyAllTo(target))
        if (kind) answer(kind, target)
    }
    // Reply to list (Ctrl Shift L): only to mail that came through a list people can post to.
    property var canReplyListTo: id => false
    function replyToList() {
        const target = keyTarget()
        const kind = coreObject.replyListKind(target, target !== -1 && canReplyListTo(target))
        if (kind) answer(kind, target)
    }
    // Focus is in the reply box, also on its buttons: its own keys (Ctrl Shift L) win.
    readonly property bool replyFocused: {
        for (let item = Window.activeFocusItem; item; item = item.parent)
            if (item === replyEditor) return true
        return false
    }
    // Forward as attachment: a new message with `msg` as its .eml file, as the server keeps it
    // (Composer.attachMessage). It needs the server, so offline it says so and opens nothing.
    function forwardAsAttachment(msg, inWindow = false) {
        if (msg < 0) return
        if (offline) {
            notify(qsTr("Connect to the internet to forward this message as an attachment"))
            return
        }
        awaiting = { kind: "new", attachedMessage: msg, inWindow }
        Composer.attachMessage(msg)
    }
    function forward() {
        const target = keyTarget()
        if (target === -1) return
        const blocked = forwardBlocked(target)
        if (blocked) notify(blocked)
        else open("forward", target)
    }
    // A mailto: link in a mail (RFC 6068): a new message to its addresses, with its Cc, Bcc,
    // subject and body.
    function newMessageFromLink(link) {
        const fields = mailtoFields(link)
        open("new", -1, fields.to, fields, "", "link")
    }
    // The parts of a mailto: link: { to, cc, bcc, subject, body }. The link is the sender's
    // text: an escape that does not decode stays as it is written, and nothing throws.
    function mailtoFields(link) {
        return JSON.parse(coreObject.mailtoFields(String(link)))
    }

    function isReply(kind) { return coreObject.isReply(String(kind ?? "")) }
    function keyOf(state) { return coreObject.keyOf(JSON.stringify(state ?? null)) }
    function account(id) {
        if (typeof id !== "number") return null
        return JSON.parse(coreObject.account(id, JSON.stringify(accounts)))
    }
    function accountAt(address) {
        return JSON.parse(coreObject.accountAt(String(address ?? ""), JSON.stringify(accounts)))
    }
    function title(state) {
        const subject = coreObject.subjectOf(JSON.stringify(state ?? null))
        return subject !== "" ? subject : qsTr("No subject")
    }
    // Nothing written: a reply's recipients and a reply's or a forward's subject come with it.
    function empty(state) { return coreObject.empty(JSON.stringify(state ?? null)) }

    // Signatures (artboard Signatures, docs/adr/0025). A composition gets its sender's signature
    // as one block under the text, not as text in the editor: new mail always (unless a migrated
    // signature had new mail off), a reply or a forward when "Replies and forwards" is on, above
    // the quote when "Above the quoted mail" is on, else after it. `state.signature` is
    // { address, stored, below, block: true }: the draft keeps the signature it carries. A
    // change of From swaps the block; "Remove from this message" takes it away for this
    // composition only (`signatureOff`), and Undo puts it back.
    // Drafts from before the block have it in the editor's text: { address, html, below, suffix },
    // where `suffix` is the editor text from the end of the person's text, as Mailbox put it
    // there. While the text still ends with it, a change of From takes it out for the new
    // sender's block; once the person changed it, it is their text and From changes leave it.
    function signatureFor(state) {
        return JSON.parse(coreObject.signatureFor(JSON.stringify(state ?? null), JSON.stringify(accounts)))
    }
    // The text without a signature Mailbox put there and the person left as it is.
    function typedText(state) { return coreObject.typedText(JSON.stringify(state ?? null)) }
    // The signature of a composition that has none decided yet (`signature` undefined).
    function withSignature(editor, state) {
        return JSON.parse(coreObject.withSignature(JSON.stringify(state ?? null), JSON.stringify(accounts)))
    }
    // From changed to `next` (a state with the new account and address): the signature follows.
    function swapSignature(editor, next) {
        const plan = JSON.parse(coreObject.signatureSwapPlan(
            JSON.stringify(next ?? null), editor.content().text, JSON.stringify(accounts)))
        if (plan.action === "remove") {
            editor.remove(editor.length - plan.suffixLength, editor.length)
            const now = editor.content()
            return Object.assign({}, plan.state, { text: now.text, html: now.html })
        }
        return plan.state
    }
    // The signature a request sends: a block's stored form, or the editor HTML of a draft from
    // before the block.
    function signatureUse(state) {
        return JSON.parse(coreObject.signatureUse(JSON.stringify(state ?? null)))
    }
    // "Remove from this message": the block goes for this composition; the toast's Undo puts it back.
    function removeSignature(x) {
        const state = stateOf(x)
        if (!state?.signature) return
        const kept = state.signature
        const draftId = state.draftId
        setState(x, Object.assign({}, fieldsOf(x, false), { signature: null, signatureOff: true }))
        writerOf(x).edit()
        showToast({ message: qsTr("Signature removed"), action: qsTr("Undo"), undo: true }, () => {
            const host = hostWhere(s => s.draftId === draftId)
            if (!host) return
            setState(host, Object.assign({}, fieldsOf(host, false), { signature: kept, signatureOff: false }))
            writerOf(host).edit()
        }, slotOf(x))
    }
    // "Edit signature": the signature window for the composition's From address.
    signal signatureEditRequested(real account, int tone, string address, string name)
    function editSignature(x) {
        const target = JSON.parse(coreObject.signatureEditTarget(
            JSON.stringify(stateOf(x) ?? null), JSON.stringify(accounts)))
        if (!target) return
        signatureEditRequested(target.account, target.tone, target.address, target.name)
    }
    // The signature window saved: an open composition that shows the sender's block shows the new
    // one. A saved draft that is not open keeps the signature it carries.
    function refreshSignatures() {
        for (const host of hosts()) {
            const state = stateOf(host)
            if (!state) continue
            const next = JSON.parse(coreObject.signatureRefresh(JSON.stringify(state), JSON.stringify(accounts)))
            if (next) setState(host, next)
        }
    }
    // The block a composer shows for `state`.
    function blockOf(state) { return JSON.parse(coreObject.blockOf(JSON.stringify(state ?? null))) }
    // The person picked `address` in a From picker of `host` (`true`: the reply, `false`: the
    // sheet, or a window).
    function chooseFrom(host, address) {
        const sender = senderAt(address)
        const state = stateOf(host)
        if (!sender || !state) return
        const fields = fieldsOf(host, false)
        const editor = editorOf(host)
        const caret = editor.cursorPosition
        const next = swapSignature(editor, Object.assign({}, fields, { account: sender.account, from: sender.address }))
        editor.cursorPosition = Math.min(caret, editor.length)
        setState(host, next)
    }

    // A reply or a forward of a message starts.
    signal answering()
    // `link`: a mailto: link's { cc, bcc, subject, body } for a new message. `selection`: the
    // text selected in the reader, which a new reply quotes alone.
    function open(kind, msg, address = "", link = null, selection = "", via = "button") {
        if (kind !== "new") answering()
        // The thread's box holds a reply on its way to the Outbox: R and F wait for it.
        const check = coreObject.openReplyCheck(String(kind ?? ""), msg, JSON.stringify(replyState ?? null),
            inThread(msg), replyState ? sends.submitting(replyState.key) : false)
        if (check === "ignore") return
        if (check === "same") {
            replyEditor.mode = kind
            focusReply()
            return
        }
        let current = null
        let reply = null
        if (check === "commit") {
            commitCompleteInputs(replyEditor.recipientEditor)
            current = replyFields(false)
            reply = { message: replyState.message, fields: current }
        }
        const plan = JSON.parse(coreObject.openPlan(JSON.stringify({
            kind: kind, message: msg, address: address, link: link, selection: selection,
            currentMessage: message, threadMessages: JSON.stringify(threadMessages),
            sendRecords: sendFactsJson, versionsJson: JSON.stringify(versions), reply: reply,
            closedReply: closedReply ?? null,
            writes: Object.entries(writes).map(([id, w]) => ({ remove: w.remove, state: w.state })),
            drafts: JSON.parse(Composer.draftsJson),
            windowDraftIds: windows.map(w => w.state?.draftId ?? "")
        })))
        if (plan.clearReply) {
            // Nothing written: it closes here, with no draft, and opens there.
            replyWriter.stop()
            if (plan.submitRemove) submit(current, true)
            replyState = null
        }
        if (plan.action === "switchMode") { replyEditor.mode = kind; focusReply(); return }
        if (plan.action === "move") { awaiting = plan.awaiting; Composer.start(plan.startKind, msg); return }
        if (plan.action === "showClosed" || plan.action === "showWriting") { show(plan.state); return }
        if (plan.action === "raise") { raiseWindow(windows[plan.windowIndex]); return }
        if (plan.action === "resume") { awaiting = plan.awaiting; resumeDraft(plan.draftId); return }
        awaiting = plan.awaiting
        Composer.start(kind, msg)
    }
    // As open(), from a thread in a window of its own (ReaderWindow): the composition opens in a
    // window too, and the main window and its thread stay as they are. `origin`: that thread and
    // its Account's address. One draft per Message, as in the reader: one that the main window
    // holds moves to a window.
    function openBeside(origin, kind, msg, address = "", link = null, selection = "") {
        const list = hosts()
        const plan = JSON.parse(coreObject.openBesidePlan(JSON.stringify({
            kind: kind, message: msg, address: address, link: link, selection: selection,
            origin: origin ?? null,
            hosts: list.map(h => {
                const state = stateOf(h)
                return { state: state ?? null, isWindow: windows.includes(h),
                         submitting: state ? sends.submitting(state.key) : false }
            }),
            closedReply: closedReply ?? null,
            writes: Object.entries(writes).map(([id, w]) => ({ remove: w.remove, state: w.state })),
            drafts: drafts
        })))
        if (plan.action === "ignore") return
        if (plan.action === "raise") { raiseWindow(list[plan.hostIndex]); return }
        if (plan.action === "switchPopOut") {
            const host = list[plan.hostIndex]
            switchMode(host, kind)
            popOut(host)
            return
        }
        if (plan.action === "openWindow") {
            if (plan.clearClosed) closedReply = null
            openWindow(plan.state)
            return
        }
        if (plan.action === "resume") { awaiting = plan.awaiting; resumeDraft(plan.draftId); return }
        awaiting = plan.awaiting
        Composer.start(kind, msg)
    }
    // A reply from the reader (R, Shift R, Reply, Reply all, Reply to list): with text selected
    // in the message it answers, as Apple Mail does, the quote is that text only. `selectionOf(id,
    // done)` gives the message's selection to `done` ("" for none); without it, no selection.
    property var selectionOf: null
    function answer(kind, msg) {
        if (!coreObject.answerNeedsSelection(!!selectionOf, JSON.stringify(replyState ?? null), msg)) {
            open(kind, msg)
            return
        }
        selectionOf(msg, text => open(kind, msg, "", null, String(text ?? "").trim() ? String(text) : ""))
    }

    // Opens a composition: a reply to the open thread in the reader (unless `inSheet`), everything
    // else in the sheet.
    function show(state, inSheet) {
        readSnippets()
        const plan = JSON.parse(coreObject.showPlan(JSON.stringify({
            state: state ?? null, inSheet: !!inSheet, sheetVisible: sheet.visible,
            accountsJson: JSON.stringify(accounts),
            windowDraftIds: windows.map(w => w.state?.draftId ?? ""),
            threadMessagesJson: JSON.stringify(threadMessages), sendRecordsJson: sendFactsJson,
            currentMessage: message,
            sheetState: sheetState ?? null,
            sheetEmpty: sheetState ? empty(sheetFields(false)) : true
        })))
        state = plan.state
        if (plan.action === "raise") { raiseWindow(windows[plan.windowIndex]); return }
        // A draft last written in a window opens in a window again (Undo after a send from one).
        if (plan.action === "window") { openWindow(state); return }
        if (plan.action === "reply") {
            if (showOpenThread) showOpenThread()
            if (replyState) closeReply(false)
            closedReply = null
            hydrating = true
            replyState = state
            replyEditor.mode = state.kind
            replyEditor.spellCheck.ignored = []
            replyEditor.recipientEditor.reset(!!state.ccShown, !!state.bccShown)
            loadBody(replyEditor.editor, state)
            replyState = state = withSignature(replyEditor.editor, state)
            restoreInputs(replyEditor.recipientEditor, state)
            restoreChoices(replyEditor.sendButton, state)
            loadQuote(state)
            loadOriginal(state)
            hydrating = false
            replyWriter.reset(revision(state) > 0)
            if (!revision(state) && !empty(state)) replyWriter.edit()
            // The caret where it was; a new reply starts above the folded quote. A send that comes
            // back has its caret at the end, and its focus when the stage lands it.
            if (restoringSend) replyEditor.editor.cursorPosition = replyEditor.editor.length
            else focusReply(state.cursor ?? state.text.length)
            return
        }
        // Another message while the sheet holds one: the one there moves to its own window, as
        // Gmail keeps each open draft on screen. An empty one just goes.
        if (plan.popOutSheet) popOut(sheet, false)
        if (sheetState) sheetWriter.flush()
        hydrating = true
        sheetState = state
        sheetState = state = hydrate(sheet, state)
        if (!workspaceActive) sheetSuspended = true
        else if (restoringSend) sheet.arriveQuietly()
        else sheet.open()
        if (restoringSend) sheet.bodyEditor.cursorPosition = sheet.bodyEditor.length
        else if (state.cursor !== undefined) sheet.bodyEditor.cursorPosition = Math.min(state.cursor, sheet.bodyEditor.length)
        hydrating = false
        sheetWriter.reset(revision(state) > 0)
        if (!revision(state) && !empty(state)) sheetWriter.edit()
    }

    // Fills a sheet or window `form` with `state`; returns the state with its signature.
    function hydrate(form, state) {
        form.title = titleOf(state)
        form.subject = state.subject
        form.recipientEditor.reset(!!state.ccShown, !!state.bccShown)
        loadBody(form.bodyEditor, state)
        state = withSignature(form.bodyEditor, state)
        restoreInputs(form.recipientEditor, state)
        restoreChoices(form.sendButton, state)
        loadQuote(state)
        loadOriginal(state)
        return state
    }
    // The composer's title: its mode, or "New message".
    function titleOf(state) {
        if (!state) return ""
        const key = coreObject.titleKey(JSON.stringify(state))
        if (key === "forward") return qsTr("Forward")
        if (key === "replyAll") return qsTr("Reply all")
        if (key === "replyList") return qsTr("Reply to list")
        if (key === "reply") return qsTr("Reply")
        return qsTr("New message")
    }
    // The modes a reply or a forward can switch to in the sheet or a window, as the reply box's
    // switch shows them: Reply all when it adds people, Reply to list for list mail.
    function modesOf(state) {
        if (!state) return []
        const labels = JSON.stringify({ reply: qsTr("Reply"), replyAll: qsTr("Reply all"),
            replyList: qsTr("Reply to list"), forward: qsTr("Forward") })
        return JSON.parse(coreObject.modesOf(JSON.stringify(state), forwardBlocked(state.message), labels))
    }

    function linkRecipients(link) {
        return JSON.parse(coreObject.linkRecipients(link?.cc ?? "", link?.bcc ?? ""))
    }

    // A composition's body into an editor: its formatted HTML, or its text (plain text mode, and
    // drafts from before the formatted editor).
    function loadBody(editor, state) {
        editor.plainText = !!state.plain
        showInline(editor, state)
        editor.load(state.plain ? "" : state.html ?? "", state.text)
    }

    // Images. A pasted or dropped image file goes in the text as `cid:<id>` and is a part of the
    // mail (`inlineFiles`, which also holds the images a quoted HTML original shows: `original`).
    // The parts follow the text at each save: an image deleted from it is not sent, and one that
    // an undo brings back is added again from its file (`pastedImages`: id → { sourceUrl, name },
    // for this run of the app).
    property var pastedImages: ({})
    // The draft files that show an image: [draftId, fileId] → its id.
    property var imageRequests: ({})
    function withInline(editor, state) {
        const shown = editor.plainText ? [] : editor.format.imageIds()
        return JSON.parse(coreObject.withInline(JSON.stringify(state ?? null), JSON.stringify(shown),
            JSON.stringify(pastedImages)))
    }
    // The first free stored file position after the chips and the pasted images.
    function nextFilePosition(state) {
        return coreObject.nextFilePosition(JSON.stringify(state ?? null))
    }
    // The first free position for the images of an original, apart from the files above. A reply
    // that moved never uses a position again: the draft's store may still hold the image of the
    // message it left there, and would send that one.
    function nextOriginalPosition(state) {
        return coreObject.nextOriginalPosition(JSON.stringify(state ?? null))
    }
    // The images of `state` into `editor`: from their file, else from the draft's store.
    function showInline(editor, state) {
        for (const f of state.inlineFiles ?? []) {
            if (!f.contentId || (f.sourceUrl && editor.format.addImage(f.contentId, f.sourceUrl))) continue
            if (f.fileId && f.state !== "adding") {
                imageRequests[JSON.stringify([state.draftId, f.fileId])] = f.contentId
                Composer.prepareDraftFile(state.draftId, f.fileId, f.name)
            }
        }
    }
    function fileName(url) { return coreObject.fileName(String(url)) }
    // Image files into the text of composer `x` at `position` (the caret when left out).
    // The path of a composer, for the counts: the reply in the reader, the sheet or a window.
    function pathOf(x) {
        const host = hostOf(x)
        return host === replyEditor ? "reply_box" : host === sheet ? "compose_sheet" : "compose_window"
    }
    function addImages(x, urls, position, via = "drag") {
        const host = hostOf(x)
        if (!stateOf(host) || !urls.length) return
        const editor = editorOf(host)
        editor.forceActiveFocus()
        let at = position ?? editor.cursorPosition
        for (const url of urls) {
            const id = Composer.newDraftId() + "@mailbox.local"
            pastedImages[id] = { sourceUrl: String(url), name: fileName(url) }
            editor.insertImage(id, url, at)
            at = editor.cursorPosition
        }
        setState(host, fieldsOf(host, false))
        const writer = writerOf(host)
        writer.edit()
        writer.flush()
    }

    // Quotes. A reply's quote and a forward's message wait folded under the text, and a send
    // quotes the original with its layout (compose::Request::body). "•••" puts them in the text
    // (`quoteInText`) as the editor's HTML that Composer.loadQuote reads; the person can then trim
    // or delete them, and the send takes what is left. `quotes`: "reply:<id>" or "forward:<id>" →
    // { html, text }, read when a composition opens.
    property var quotes: ({})
    // The composition that waits for its quote to go in its text: { draftId, kind } (kind reply,
    // forward or selection), or null.
    property var quoteWaiting: null
    function quoteKind(state) { return coreObject.quoteKind(String(state.kind ?? "")) }
    function canUnfold(state) { return coreObject.canUnfold(JSON.stringify(state ?? null)) }
    function loadQuote(state) {
        if (canUnfold(state) && !quotes[quoteKind(state) + ":" + state.message])
            Composer.loadQuote(quoteKind(state), state.message)
    }
    // The original's body and files. `loading` says what a composition waits for (compose::Loading:
    // body, files or nothing), "failed" (it tries again) or "gone", and `originalFiles` holds the
    // files once they are known ([] for none). They come after the composer opens; the draft keeps
    // both, so one that closed in that time asks again when it opens. A forward from before
    // `loading`, or one that an agent wrote, asks too: it never leaves without them (originalStatus).
    function needsOriginal(state) { return coreObject.needsOriginal(JSON.stringify(state ?? null)) }
    // The Messages whose original is on its way: each has one download at a time, and its answer is
    // for every composition of that Message.
    property var originalsAsked: ({})
    function loadOriginal(state) {
        if (!needsOriginal(state) || originalsAsked[state.message]) return
        originalsAsked[state.message] = true
        Composer.loadOriginal(state.message)
    }
    // What Send and Send later wait for, or "": both build the mail with the original in it. A
    // reply waits for the text it quotes while that downloads, never for the files, and leaves
    // without the text when it could not come.
    function originalStatus(state) {
        const status = coreObject.originalStatus(JSON.stringify(state ?? null))
        if (status === "downloading") return qsTr("Downloading the original message…")
        if (status === "adding") return qsTr("Adding files…")
        if (status.startsWith("error:")) return status.slice(6)
        return ""
    }
    // The tooltip of a Send that waits: the footer can be too narrow for all of `originalStatus`.
    function sendReason(state) { return textEditor.sendReason(state) || originalStatus(state) }
    // The network or the server can come back while the composer is open.
    Timer {
        interval: 15000
        repeat: true
        running: flow.hosts().some(h => flow.needsOriginal(flow.stateOf(h)) && flow.stateOf(h).loading === "failed")
        onTriggered: {
            for (const host of flow.hosts())
                if (flow.stateOf(host)?.loading === "failed") flow.loadOriginal(flow.stateOf(host))
        }
    }
    function openQuote(x) {
        const host = hostOf(x)
        const state = stateOf(host)
        if (!canUnfold(state)) return
        const quote = quotes[quoteKind(state) + ":" + state.message]
        if (quote) {
            insertQuote(host, quote)
            return
        }
        quoteWaiting = { draftId: state.draftId, kind: quoteKind(state) }
        Composer.loadQuote(quoteKind(state), state.message)
    }
    // The quote after the text, as its last lines; the caret stays where it was. `kind`: reply,
    // forward, or selection (only the text the person selected in the reader).
    function insertQuote(host, quote, kind) {
        const editor = editorOf(host)
        editor.forceActiveFocus()
        setState(host, placeQuote(editor, fieldsOf(host, false), quote, kind ?? quoteKind(stateOf(host))))
    }
    // `state` with `quote` put at the end of `editor`'s text; `quotePlaced` remembers it as
    // Mailbox put it there.
    function placeQuote(editor, state, quote, kind) {
        const caret = editor.cursorPosition
        showInline(editor, state)
        const start = editor.length
        // Over a reply's quote in an empty text, an empty line for the person's words.
        const gap = start > 0 || kind !== "forward" ? "\n\n" : ""
        if (editor.plainText) {
            editor.format.insertPlain(gap + quote.text, start, start)
        } else {
            if (start === 0 && gap) editor.format.insertPlain("\n", 0, 0)
            editor.format.appendHtml(quote.html)
        }
        editor.cursorPosition = caret
        const placed = editor.getText(start, editor.length).replace(/[\u2028\u2029]/g, "\n")
        const body = editor.content()
        return withInline(editor, Object.assign({}, state, { text: body.text, html: body.html, quoteInText: true,
            quotePlaced: { kind, text: placed }, selectionQuote: kind === "selection" ? quote : state.selectionQuote }))
    }
    // The More menu's "Plain text": rich to plain keeps the text with its lists, links and quotes
    // written out and drops the formats; plain to rich keeps the text as it is.
    // Images in the text become attached files: plain text has no images.
    function setPlainText(host, on) {
        const editor = editorOf(host)
        if (editor.plainText === on) return
        const state = stateOf(host)
        const shown = editor.format.imageIds()
        if (on) {
            const text = Composer.plainText(editor.format.html())
            editor.plainText = true
            editor.load("", text)
        } else {
            editor.plainText = false
        }
        const next = fieldsOf(host, false)
        setState(host, next)
        const plan = JSON.parse(coreObject.plainTextPlan(JSON.stringify(state ?? null),
            JSON.stringify(next ?? null), JSON.stringify(shown), JSON.stringify(pastedImages)))
        if (!plan.changed) return
        changeFiles(next, plan.attachments, plan.nextFilePos)
    }
    // Snippets (Settings › Compose › Snippets): [{ name, subject, html, text }] as JSON in the
    // settings file. The settings page writes the file at once; the composers read it again when
    // a composition opens. In a composer, ";" at the start of a word or Ctrl ; picks one
    // (SnippetPicker), which goes in at the caret with its variables filled (snippetValues).
    property var snippets: []
    readonly property var snippetRows: JSON.parse(coreObject.snippetRows(JSON.stringify(snippets)))
    function readSnippets() {
        snippets = JSON.parse(coreObject.parseSnippets(String(settings.value("snippets", "[]"))))
    }
    // The values of a snippet's variables in `state`: the first To recipient's name, first name
    // and address, the sender's name and today's date. One with no value stays a placeholder.
    function snippetValues(state) {
        return JSON.parse(coreObject.snippetValues(JSON.stringify(state ?? null), JSON.stringify(accounts),
            new Date().toLocaleDateString(Qt.locale(), Locale.LongFormat)))
    }
    // Snippet `index` in composer `x` in place of its text from `from` to `to`; its subject too
    // when the message has none.
    function insertSnippet(x, index, from, to) {
        const host = hostOf(x)
        const state = stateOf(host)
        const snippet = snippets[index]
        if (!state || !snippet) return
        const editor = editorOf(host)
        const values = JSON.stringify(snippetValues(state))
        const html = Composer.fillSnippet(snippet.html ?? "", values, true)
        editor.forceActiveFocus()
        editor.cursorPosition = editor.plainText ? editor.format.insertPlain(Composer.plainText(html), from, to)
            : editor.format.insertHtml(html, from, to)
        const form = host === replyEditor ? null : formOf(host)
        if (form && snippet.subject && form.subject.trim() === "")
            form.subject = Composer.fillSnippet(snippet.subject, values, false)
    }

    // Compose in plain text (Settings › Appearance › Compose): Settings writes it later, so it
    // is read from the file when a composition starts.
    function plainByDefault() { return String(settings.value("plainText", false)) === "true" }

    function inputs(fields) {
        return {to: fields.toInput.text, cc: fields.ccInput.text, bcc: fields.bccInput.text}
    }
    function commitCompleteInputs(fields) {
        for (const field of ["to", "cc", "bcc"]) {
            const row = fields.rowFor(field)
            if (!row.input.text.trim()) continue
            if (coreObject.completeRecipientsShouldCommit(Composer.recipients(row.input.text))) row.commit()
        }
    }
    function restoreInputs(fields, state) {
        const saved = state.pendingInputs
        if (!saved) return
        fields.toInput.text = saved.to ?? ""
        fields.ccInput.text = saved.cc ?? ""
        fields.bccInput.text = saved.bcc ?? ""
    }
    function sheetFields(commit = true) { return formFields(sheet, sheetState, commit) }
    // `state` with what the sheet's or a window's `form` shows now.
    function formFields(form, state, commit = true) {
        if (commit) form.recipientEditor.commitPending()
        const body = form.bodyEditor.content()
        return withInline(form.bodyEditor, Object.assign({}, state, choicesOf(form.sendButton), {
            ccShown: form.recipientEditor.ccShown, bccShown: form.recipientEditor.bccShown,
            pendingInputs: inputs(form.recipientEditor), subject: form.subject,
            text: body.text, html: body.html, plain: form.bodyEditor.plainText
        }))
    }
    function replyFields(commit = true) {
        if (commit) replyEditor.recipientEditor.commitPending()
        const body = replyEditor.editor.content()
        return withInline(replyEditor.editor, Object.assign({}, replyState, choicesOf(replyEditor.sendButton), {
            pendingInputs: inputs(replyEditor.recipientEditor), text: body.text, html: body.html,
            plain: replyEditor.editor.plainText, ccShown: replyEditor.recipientEditor.ccShown,
            bccShown: replyEditor.recipientEditor.bccShown
        }))
    }
    // The send menu's choices that go with the send (SendButton): "Remind me if no reply" (days,
    // or a picked time in ms) and "Cancel if someone replies". They are part of the composition:
    // its draft and a pop out keep them.
    function choicesOf(button) {
        return { remindDays: button.remindDays, remindAt: button.remindDate ? button.remindDate.getTime() : null,
                 cancelOnReply: button.cancelOnReply }
    }
    function restoreChoices(button, state) {
        button.remindDays = state.remindDays ?? 0
        button.remindDate = state.remindAt ? new Date(state.remindAt) : null
        button.cancelOnReply = !!state.cancelOnReply
    }

    // Switching mode changes the suggested recipients and the subject. Keep all explicit edits,
    // including removing a default or moving someone out of the visible headers into Bcc.
    // Forward suggests nobody.
    function withReplyMode(state, kind) {
        return JSON.parse(coreObject.withReplyMode(JSON.stringify(state ?? null), kind))
    }
    // The subject in mode `kind`: the mode's own while the person left it, else their subject
    // with "Re:" or "Fwd:" in place of the prefix it has.
    function modeSubject(state, kind) {
        return coreObject.modeSubject(JSON.stringify(state ?? null), kind)
    }
    // The mode switch of a reply in the reader, the sheet or a window (Reply, Reply all, Reply to
    // list, Forward): the text stays; the recipients, the subject, a forward's files and the quote
    // follow the mode (withReplyMode, withModeQuote).
    function switchMode(x, kind) {
        const host = hostOf(x)
        const state = stateOf(host)
        if (!state || state.kind === kind || state.kind === "new") return
        // Addresses still being typed become chips first, so they count as added by hand.
        formOf(host).recipientEditor.commitPending()
        const next = withModeQuote(host, withReplyMode(fieldsOf(host, false), kind))
        setState(host, next)
        if (host !== replyEditor) {
            const form = formOf(host)
            form.title = titleOf(next)
            form.subject = next.subject
        }
        loadQuote(next)
        loadOriginal(next)
    }
    // An unfolded quote follows the mode: a reply's quote and a forward's message take each
    // other's place while the text ends with it as Mailbox put it there (`quotePlaced`). Once
    // the person changed it, it is their text and stays.
    function withModeQuote(host, next) {
        const editor = editorOf(host)
        const plan = JSON.parse(coreObject.modeQuotePlan(JSON.stringify(next ?? null), editor.content().text))
        if (plan.action === "keep") return next
        if (plan.action === "clearPlaced") return plan.state
        const caret = editor.cursorPosition
        editor.remove(editor.length - plan.removeLength, editor.length)
        editor.cursorPosition = Math.min(caret, editor.length)
        const body = editor.content()
        const folded = Object.assign({}, next, { text: body.text, html: body.html, quoteInText: false, quotePlaced: null })
        // Back to a reply from a forward of a selection quote: the selection again.
        const quote = plan.useSelectionQuote ? next.selectionQuote : quotes[plan.quoteKind + ":" + next.message]
        if (quote) return placeQuote(editor, folded, quote, plan.useSelectionQuote ? "selection" : plan.quoteKind)
        quoteWaiting = { draftId: plan.draftId, kind: plan.quoteKind }
        Composer.loadQuote(plan.quoteKind, next.message)
        return folded
    }
    // A forward carries the original's files as chips the person can remove; a reply does not.
    // Chips from the original have `forwarded`. They are ready at once: the bytes are
    // already on disk, and the first draft save (a send saves first) stores them.
    function withForwardedFiles(state) {
        return JSON.parse(coreObject.withForwardedFiles(JSON.stringify(state ?? null)))
    }
    // The box answers another Message of the thread: its mode, text and hand-added recipients stay.
    function moved(state, s) {
        return JSON.parse(coreObject.moved(JSON.stringify(state ?? null), JSON.stringify(s ?? null)))
    }
    // The box goes to another Message with its text; the toast's Undo brings it back to `from`
    // with its old recipients.
    function moveReply(next, from) {
        const caret = replyEditor.editor.cursorPosition
        replyWriter.stop()
        replyState = next
        loadOriginal(next)
        replyWriter.edit()
        focusReply(caret)
        const name = senderName(next.message)
        showToast({ message: name ? qsTr("Reply moved to %1’s message").arg(name) : qsTr("Reply moved"),
                    icon: "reply", action: qsTr("Undo"), kbd: Keymap.hint("app.undo"), undo: true }, () => {
            if (replyState?.draftId !== from.draftId || !inThread(from.message)) return
            const now = replyFields(false)
            // The original's files go back with its message; the files added since then stay.
            moveReply(JSON.parse(coreObject.moveReplyUndoState(JSON.stringify(now), JSON.stringify(from))), now)
        })
    }
    // Focus into the box: the body with the caret at `caret`, or To for a new forward.
    function focusReply(caret = -1) {
        const target = coreObject.focusReplyTarget(workspaceActive, JSON.stringify(replyState ?? null),
            replyEditor.editor.length)
        if (target === "to") {
            replyEditor.recipientEditor.toInput.forceActiveFocus()
        } else if (target === "body") {
            replyEditor.editor.forceActiveFocus()
            if (caret >= 0) replyEditor.editor.cursorPosition = Math.min(caret, replyEditor.editor.length)
        }
    }

    function editRecipients(host, entries, field, removeIndex = -1) {
        const state = stateOf(host)
        if (!state) return
        setState(host, JSON.parse(coreObject.editRecipients(JSON.stringify(state),
            JSON.stringify(entries ?? []), field ?? "", removeIndex)))
    }

    function suggest(text, state) {
        const plan = JSON.parse(coreObject.suggestInput(JSON.stringify(state ?? null), String(text ?? "")))
        if (!plan.ok) return []
        return JSON.parse(Composer.suggest(plan.query, JSON.stringify(plan.emails)))
    }

    function acceptPerson(host, person, field) {
        if (person) editRecipients(host, [{ name: person.label, email: person.email, invalid: false }], field)
    }


    // Esc on the reply: it closes to the draft line and its text stays. With nothing written, no
    // draft stays. `focusBack`: focus goes to the Reply button of its Message. A reply on its way
    // to the Outbox stays with its send, also when its thread goes (J, K): it is no draft line.
    function closeReply(focusBack = true) {
        if (!coreObject.replyNotSubmitting(!!replyState, replyState ? sends.submitting(replyState.key) : false))
            return
        commitCompleteInputs(replyEditor.recipientEditor)
        const plan = JSON.parse(coreObject.closeReplyState(JSON.stringify(replyFields(false)),
            replyEditor.editor.cursorPosition))
        replyWriter.flush()
        closedReply = plan.closedReply
        replyState = null
        if (focusBack) replyLeft(plan.message)
    }

    function discard(state) {
        submit(state, true)
        showToast({ message: qsTr("Draft discarded"), icon: "trash", action: qsTr("Undo"), kbd: Keymap.hint("app.undo"), undo: true }, () => { submit(state, false); show(state) })
    }

    // `options.at`: Send later's time (a Date); `options.archive`: Send and archive;
    // `options.checked`: the checks before a send already asked.
    function send(state, options = {}) {
        // The person's own editor still writes the text: Send waits until it quits. A composition
        // on its way to the Outbox goes there once.
        if (coreObject.sendBlocked(fileStatus(state), sends.submitting(state.key),
                accounts.some(a => a.id === state.account), textEditor.locked(state)))
            return
        if (!options.checked && askBeforeSend(state, options))
            return
        const host = hostWhere(s => s.key === state.key) ?? sheet
        const watch = watchOf(formOf(host)?.sendButton ?? null, options.at ?? null)
        const writer = writerOf(host)
        writer.stop()
        writer.dirty = false
        submit(state, false)
        const origin = host === replyEditor ? "reply" : host === sheet ? "sheet" : "window"
        const undoMs = JSON.parse(coreObject.sendUndoPlan(!!options.at, undoSeconds(), origin, Theme.motionScale))
        // The keys go to the reader while the reply is on its way: Z takes it back, J and K go on.
        // Before the box goes inert, which keeps the keys it has.
        if (host === replyEditor && inlineEditing) forceActiveFocus()
        const r = sends.begin(state, options, origin, slotOf(host), undoMs)
        // After the checks no click or key pressed Send: its press plays now.
        stage?.press(r, !!options.checked)
        Composer.send(state.key, coreObject.sendRequest(JSON.stringify(state), JSON.stringify(accounts),
            options.at ? options.at.getTime() / 1000 : -1,
            watch.remindAt == null ? "" : String(watch.remindAt), !!watch.cancelOnReply,
            undoMs == null ? -1 : undoMs))
    }
    // The fold of the reply box or the sheet into its countdown belongs to the undo window, so the
    // countdown lands with the whole time the person chose. A window does not fold.
    function foldMs(origin) { return coreObject.foldMs(String(origin), Theme.motionScale) }
    // The images a send shows by `cid:` (compose::InlineFile).
    function inlineIds(state) { return JSON.parse(coreObject.inlineIds(JSON.stringify(state ?? null))) }
    // The send menu's "Remind me if no reply" and "Cancel if someone replies" for a send at `at`
    // (a Date, or null for now): { remindAt (Unix seconds or null), cancelOnReply }. Cancel
    // goes with Send later only.
    function watchOf(button, at) {
        const remind = button?.remindFor(at) ?? null
        return JSON.parse(coreObject.watchValues(remind ? remind.getTime() : -1, !!button?.cancelOnReply, !!at))
    }
    // Send and archive takes this thread out of the Inbox once the mail is in the Outbox; its
    // Undo brings the thread back, and the reply opens in it again.
    signal archiveRequested(real thread)
    signal archiveUndone(real thread)
    // Whether Send and archive can take `thread` out of the Inbox (it is there, and its account
    // can archive). The shell knows; without one, Send and archive does not show.
    property var canArchive: thread => false
    function canSendAndArchive(state) {
        if (!state) return false
        return coreObject.canSendAndArchive(JSON.stringify(state), state.thread > 0 ? canArchive(state.thread) : false)
    }
    // Settings › Appearance › Compose › Undo send: 0 (off), 5, 10, 20 or 30 seconds. The
    // settings page writes the file at once; each send takes the value as it goes.
    function undoSeconds() { return Number(settings.value("undoSend", 5)) }
    // Settings › Compose › "Mark addresses outside my domains": the domains while it is on, else
    // []. Chips outside them show the warning tone, and the checks before a send count them.
    property var internalDomains: []
    // The addresses of a composition outside those domains, lower case: their chips.
    function externalOf(state) {
        if (!state || !internalDomains.length) return []
        return JSON.parse(coreObject.externalOf(JSON.stringify(state), JSON.stringify(internalDomains)))
    }
    Binding { target: sheet.recipientEditor; property: "externalEmails"; value: flow.externalOf(flow.sheetState) }
    Binding { target: flow.replyEditor?.recipientEditor ?? null; property: "externalEmails"; value: flow.externalOf(flow.replyState) }
    // Cancel if someone replies: in a reply only.
    Binding { target: sheet.sendButton; property: "canCancelOnReply"; value: flow.isReply(flow.sheetState?.kind) }
    Binding { target: flow.replyEditor?.sendButton ?? null; property: "canCancelOnReply"; value: flow.isReply(flow.replyState?.kind) }


    // The checks before a send (compose::checks): a forgotten file, no subject, Reply all after
    // Bcc, many people. Anything found asks first; true when the dialog opened.
    readonly property alias sendCheck: popups.sendCheck
    function askBeforeSend(state, options) {
        const problems = JSON.parse(Composer.sendProblems(
            coreObject.sendCheckInput(JSON.stringify(state), JSON.stringify(internalDomains))))
        if (!problems.length) return false
        const sendCheck = popupsOf(hostWhere(s => s.key === state.key)).sendCheck
        sendCheck.composition = state
        sendCheck.options = options
        sendCheck.details = problems
        sendCheck.open()
        return true
    }
    // The dialogs and menus of a composer: a window has its own, the sheet and the reply the app's.
    function popupsOf(x) {
        const host = hostOf(x)
        return host && host !== sheet && host !== replyEditor && host.popups ? host.popups : popups
    }
    // A composer's dialogs and menus: the checks before a send, the file preview and picker, the
    // More menu and Share times. A popup opens in its own window, so each ComposeWindow has its
    // own set; the sheet and the reply use `popups`.
    component ComposerPopups: Item {
        id: set
        // Where its notices show (see showToast).
        property var slot: flow
        readonly property alias sendCheck: sendCheck
        readonly property alias fileViewer: fileViewer
        readonly property alias filePicker: filePicker
        readonly property alias folderPicker: folderPicker
        readonly property alias shareTimes: shareTimesLoader
        readonly property alias plainAsk: plainAskLoader
        // "Send anyway" or "Go back". Enter is Go back: the person pressed Ctrl Enter to send, and a
        // second habitual Enter must not send what Mailbox asked about. Ctrl Enter, as for any send,
        // is Send anyway.
        Dialog {
            id: sendCheck
            objectName: "sendCheck"
            property var composition: null
            property var options: ({})
            title: qsTr("Send this message?")
            cancelText: qsTr("Go back")
            confirmText: qsTr("Send anyway")
            enterConfirms: false
            onAccepted: {
                const state = sendCheck.composition
                sendCheck.composition = null
                flow.send(state, Object.assign({}, sendCheck.options, { checked: true }))
            }
            onRejected: sendCheck.composition = null
        }
        DraftAttachmentPreview {
            id: fileViewer
            onNotification: (message, error) => error ? flow.notify(message, set.slot) : flow.showToast({message}, null, set.slot)
        }
        Desktop.FileDialog {
            id: filePicker
            property string draftId
            title: qsTr("Attach files")
            fileMode: Desktop.FileDialog.OpenFiles
            onAccepted: flow.addFiles(draftId, selectedFiles)
        }
        Desktop.FolderDialog {
            id: folderPicker
            property string draftId
            title: qsTr("Attach a folder")
            onAccepted: flow.addFiles(draftId, [selectedFolder], "toolbar")
        }
        // The draft's More menu (booking.md H-3, H-4): booking's links and times, or "Set up
        // booking…" while it is off; then "Send later…". It and Share times are made on first use
        // and kept: a popup makes its content when it is made, and most drafts never open them.
        Loader {
            id: bookingMenuLoader
            active: false
            sourceComponent: BookingComposeMenu {
                canSendLater: flow.bookingEditor?.canSendLater ?? false
                plainText: flow.bookingEditor?.plainText ?? false
                onSpellingChosen: choice => settings.spelling = choice
                onPlainTextToggled: if (flow.bookingEditor) flow.setPlainText(flow.bookingEditor, !flow.bookingEditor.plainText)
                canUseEditor: textEditor.on
                editorName: textEditor.name
                editorOpen: textEditor.locked(flow.stateOf(flow.bookingEditor))
                onEditorRequested: if (flow.bookingEditor) textEditor.requestIn(flow.bookingEditor)
                onShareTimesRequested: flow.openShareTimes(flow.bookingEditor)
                onSendLaterRequested: Qt.callLater(() => flow.bookingEditor?.openSendMenu())
                canAttach: flow.bookingEditor?.canAttach ?? false
                onAttachFolderRequested: flow.chooseFolder(flow.stateOf(flow.bookingEditor))
                onMessage: text => flow.notify(text)
                onSetupRequested: flow.bookingSetupRequested(String(flow.stateOf(flow.bookingEditor)?.recipients?.[0]?.name ?? "").split(" ")[0])
            }
        }
        Loader {
            id: shareTimesLoader
            active: false
            sourceComponent: BookingShareTimes {
                anchor: flow.bookingEditor === flow.replyEditor ? flow.replyEditor : flow.bookingEditor?.bodyEditor ?? set
                editor: flow.bookingEditor
            }
        }
        function bookingMenu() {
            bookingMenuLoader.active = true
            return bookingMenuLoader.item
        }
        // "Write in <editor> as plain text?" (artboard ExternalEditorStates, rich), at the
        // composer's More button.
        Loader {
            id: plainAskLoader
            active: false
            sourceComponent: Popover {
                objectName: "editorPlainAsk"
                property Item opener: set
                anchor: opener
                cardWidth: 340
                // Enter writes in the editor, as the artboard's primary button says.
                initialFocus: confirmButton
                title: qsTr("Write in %1 as plain text?").arg(textEditor.name)
                // .ee-pop: the body 4px 16px 0, the foot 14px 16px 16px with no line.
                bodyPadding: [4, 16, 0, 16]
                footPadding: [14, 16, 16]
                footLine: false
                onAccepted: textEditor.answer(true)
                onRejected: textEditor.answer(false)
                footer: [
                    Button {
                        objectName: "editorPlainCancel"
                        size: "sm"
                        variant: "secondary"
                        text: qsTr("Cancel")
                        onClicked: plainAskLoader.item.reject()
                    },
                    Button {
                        id: confirmButton
                        objectName: "editorPlainConfirm"
                        size: "sm"
                        variant: "primary"
                        kbd: "Enter"
                        text: qsTr("Write in %1").arg(textEditor.name)
                        onClicked: plainAskLoader.item.accept()
                    }
                ]
                Label {
                    Layout.fillWidth: true
                    style: Theme.text.row
                    color: Theme.fgMuted
                    wrapMode: Text.WordWrap
                    text: qsTr("%1 edits plain text. This message loses its %2. Mailbox keeps the files you attached.")
                        .arg(textEditor.subject).arg(textEditor.asking?.words ?? "")
                }
            }
        }
        function askPlain(opener) {
            plainAskLoader.active = true
            plainAskLoader.item.opener = opener
            plainAskLoader.item.open()
        }
    }
    ComposerPopups { id: popups }
    // Settings › Advanced (Main's `advancedSettings`): the person's own text editor.
    property QtObject editorSettings: null
    // "Open settings" on an editor that did not start: Settings › Advanced.
    signal editorSettingsRequested()
    readonly property alias textEditor: textEditor
    TextEditorFlow {
        id: textEditor
        compose: flow
        settings: flow.editorSettings
        onSettingsRequested: flow.editorSettingsRequested()
    }
    readonly property alias attachmentPreview: popups.fileViewer
    AttachmentFiles { id: fileTypes }

    function chooseFiles(state) {
        if (!state) return
        const picker = popupsOf(hostWhere(s => s.draftId === state.draftId)).filePicker
        picker.draftId = state.draftId
        picker.open()
    }
    function chooseFolder(state) {
        if (!state) return
        const picker = popupsOf(hostWhere(s => s.draftId === state.draftId)).folderPicker
        picker.draftId = state.draftId
        picker.open()
    }
    // Clipboard files: images the text takes go in it at the caret, the others are attached.
    function pasteFiles(state) {
        if (!state) return false
        const clipboard = Composer.clipboardAttachments()
        if (!clipboard) return false
        const urls = JSON.parse(clipboard)
        const host = hostWhere(s => s.draftId === state.draftId)
        const editor = host ? editorOf(host) : null
        const images = editor ? urls.filter(url => editor.takesImage(url)) : []
        if (images.length) {
            if (editor.selectionStart !== editor.selectionEnd) editor.remove(editor.selectionStart, editor.selectionEnd)
            addImages(host, images, undefined, "paste")
        }
        const files = urls.filter(url => !images.includes(url))
        if (files.length) addFiles(state.draftId, files, "paste")
        return true
    }
    function filesOf(state) {
        return (state?.attachments ?? []).map((f, i) => {
            const id = f.fileId ?? "stored:" + i
            return Object.assign({}, f, {id, fileId: id, draftId: state.draftId,
                kind: fileTypes.kind(f.name, f.mimeType ?? ""), runsCode: fileTypes.runsCode(f.name)})
        })
    }
    function changeFiles(state, attachments, nextFilePos) {
        const host = hostWhere(s => s.draftId === state.draftId)
        if (!host) return
        setState(host, Object.assign({}, fieldsOf(host, false), {attachments, nextFilePos}))
        const writer = writerOf(host)
        writer.edit()
        writer.flush()
    }
    function addFiles(draftId, urls, via = "button") {
        const host = hostWhere(s => s.draftId === draftId)
        const state = stateOf(host)
        if (!state || !urls.length) return
        const plan = JSON.parse(coreObject.addFilesPlan(JSON.stringify(state), JSON.stringify(urls)))
        for (const duplicate of plan.duplicates) {
            formOf(host).attachmentChipAt(duplicate.index)?.forceActiveFocus()
            showToast({message: qsTr("%1 is already attached").arg(duplicate.name)}, null, slotOf(host))
        }
        if (!plan.changed) return
        changeFiles(state, plan.attachments, plan.nextFilePos)
    }
    function removeFile(state, index) {
        if (!state) return
        const plan = JSON.parse(coreObject.removeFilePlan(JSON.stringify(state), index))
        changeFiles(state, plan.attachments, plan.nextFilePos)
    }
    function previewFile(state, host, i) {
        popupsOf(host).fileViewer.showFiles(filesOf(state), i, index => host.attachmentChipAt(index))
    }
    // Send needs a recipient: a chip, or typed text that becomes chips on send.
    function hasRecipient(state, fields) {
        const pending = fields ? {
            to: fields.toInput?.text ?? "", cc: fields.ccInput?.text ?? "", bcc: fields.bccInput?.text ?? ""
        } : {}
        return coreObject.hasRecipient(JSON.stringify(state ?? null), JSON.stringify(pending))
    }
    function fileStatus(state) {
        if (!state) return ""
        const sender = account(state.account)
        const limit = sender ? Composer.sendLimit(state.account) : 0
        const status = JSON.parse(coreObject.fileStatus(JSON.stringify(state), JSON.stringify(sender), limit))
        switch (status.kind) {
        case "unreadableReason": return qsTr("Remove %1 to send.").arg(status.name)
        case "unreadable": return qsTr("Remove or replace the unreadable file to send.")
        case "adding": return qsTr("Adding files…")
        case "downloading": return qsTr("Downloading the original message…")
        case "originalError": return status.text
        case "originalAdding": return qsTr("Adding files…")
        case "tooLarge": return qsTr("These files exceed the %1 MB sending limit. Remove a file to send.").arg(status.limit)
        case "gmailBlocked": return qsTr("Gmail blocks this file type. Remove it to send.")
        default: return ""
        }
    }

    // Undo of a send. `via` is the way the person took: toast (the pill's Undo), z, card, outbox
    // (Edit in the Outbox) or delete (Delete draft: it comes back only to be discarded). A window
    // that sent it waits for it (`slot`, or the send's own).
    function undo(outbox, slot = flow, via = "toast") {
        if (!sends.undo(outbox, via)) return
        for (const s of [slot, sends.recordOf(outbox)?.slot])
            if (s && s !== flow && s.sentOutbox === outbox) s.undoing = true
        // A send that folded keeps its pill: it opens back into its composer.
        if (!unfolds(sends.recordOf(outbox), via)) closeToastsAbout(outbox)
    }
    // `r` left its box or its sheet with the stage's fold, and comes back the same way, unless it
    // only comes back to be deleted.
    function unfolds(r, via) {
        const facts = r ? { mode: r.mode, origin: r.origin, detached: r.detached } : null
        return coreObject.unfolds(!!stage, JSON.stringify(facts), String(via ?? ""))
    }
    // "Delete draft" in the Outbox (C12, C15): the Message comes back as its draft, which is
    // discarded at once with the usual "Draft discarded" and Undo.
    function deleteOutbox(outbox) { undo(outbox, flow, "delete") }
    // Z: the toast's undo, else the newest send that counts down or is on its way to the Outbox.
    function undoByKey() {
        if (undoAction !== null && toast.visible) {
            const action = undoAction
            action("z")
            // A pill's Undo leaves it to the send's undo.
            if (!pillShown) toast.close()
            return
        }
        const r = sends.undoable
        if (!r) return
        if (r.outbox >= 0) undo(r.outbox, flow, "z")
        else sends.undoSubmitting(r.key, "z")
    }

    // One toast at a time in each slot: a new one takes the place of the last, except that a
    // confirmation waits while an error shows. `undo`: Z runs `action("shortcut")`; the toast's
    // button runs it with no argument. `tone: "error"`: an action
    // that did not happen. `slot`: the app's toast (the flow) or a compose window's (slotOf).
    // `pill`: the toast is the pill of the send with that key; `quiet`: it opens with no motion of
    // its own (the stage carries it in).
    function showToast(options, action, slot = flow) {
        const toast = slot.toast
        if (coreObject.toastWaitDecision(toast.visible, slot.toastClosing, toast.error, options.tone ?? "")) {
            slot.waitingToast = { options: options, action: action }
            return
        }
        // A pill shows while its send counts down or is on its way: it may have waited behind an
        // error.
        const pill = options.pill !== undefined ? sends.recordFor(options.pill) : null
        if (options.pill !== undefined
                && !coreObject.pillAccept(!!pill, pill ? sends.target(pill) : ""))
            return
        slot.pillCovered = slot.pillCovered || (toast.visible && slot.pillShown && !pill)
        slot.pillShown = !!pill
        toastLeaves(slot)
        toast.tone = options.tone ?? ""
        toast.message = options.message ?? ""
        toast.icon = options.icon ?? "check"
        toast.action = options.action ?? ""
        toast.kbd = options.kbd ?? ""
        toast.countdown = options.countdown ?? false
        // The one-line error is a failed pill's own.
        toast.errorLine = false
        // A pill has no lifetime and stays for its send: its countdown runs from the send's
        // deadline (the stage keeps it so), over the window the person chose. Only a SendToast
        // can be a pill; a plain Toast shows the words. Another toast in its place takes neither
        // the rim's light (the pill lights it again as it shows again) nor the quit question's
        // hold of a countdown.
        if (toast.sendRecord !== undefined) {
            toast.sendRecord = !!pill
            if (!pill) {
                toast.edge = ""
                toast.held = false
            }
            if (pill && toast.countdown) toast.countdownWindow = pill.undoMs - foldMs(pill.origin)
            if (pill) toast.countdownLeft = toast.countdown ? sends.leftMs(pill) : -1
        }
        slot.toastAction = toast.action !== "" ? action : null
        slot.toastDismiss = options.onDismiss ?? null
        slot.undoAction = options.undo ? action : null
        slot.toastOutbox = options.outbox ?? -1
        if (options.quiet && !toast.visible) toast.quietOpen()
        else toast.show()
    }
    // A refused action, from the engine: the error toast.
    function notify(text, slot = flow) { showToast({ message: text, tone: "error" }, null, slot) }
    // Where a toast about composer `x` shows: a compose window's own toast, else the app's.
    function slotOf(x) {
        const host = hostOf(x)
        return windowPool.includes(host) ? host : flow
    }
    function toastActed(slot) { if (slot.toastAction) slot.toastAction() }
    function toastDismissedIn(slot) { if (slot.toastDismiss) slot.toastDismiss() }
    // The toast of `slot` goes, or gives its place to another one.
    function toastLeaves(slot) {
        const r = sends.recordOf(slot.toastOutbox)
        // A Send later's record lives for its toast's Undo only.
        if (r?.mode === "later" && !r.undoing) sends.release(r.key)
        slot.toastOutbox = -1
    }
    function toastClosedIn(slot) {
        slot.toastClosing = false
        slot.undoAction = null
        slot.toastOutbox = -1
        slot.pillShown = false
        if (slot === flow && showNextFailure()) return
        const next = slot.waitingToast
        slot.waitingToast = null
        if (next) {
            showToast(next.options, next.action, slot)
        } else if (slot.pillCovered) {
            // The toast that took a pill's place is gone: the pill shows again, as its send is now.
            slot.pillCovered = false
            const pill = sends.pillFor(slot)
            const target = pill ? sends.target(pill) : ""
            if (target === "pending") showPill(pill)
            else if (pill) (slot === flow ? flow.stage?.pills : slot.pills)?.jump(pill, slot.toast, target)
        } else if (slot !== flow && ((slot.sentOutbox >= 0 && !slot.undoing) || slot.leaving)) {
            slot.leaving = false
            finishSent(slot)
        }
    }

    // The pill of send `r` in its slot: "Sending “x”", with its countdown and Undo while the send
    // counts down (Undo send off: with neither). `quiet`: it opens with no motion of its own.
    function showPill(r, quiet = false) {
        const slot = r.slot
        const counts = coreObject.pillCounts(r.undoMs, sends.target(r))
        showToast({ message: qsTr("Sending “%1”").arg(title(r.state)), icon: "send", action: counts ? qsTr("Undo") : "",
                    kbd: counts ? Keymap.hint("app.undo") : "", countdown: counts, undo: counts, outbox: r.outbox, pill: r.key, quiet },
                  via => flow.undo(r.outbox, slot, via ?? "toast"), slot)
    }
    // The composer lets the composition go once it is in the Outbox. The sheet leaves with no
    // motion of its own when the stage carries it into the pill; a Send later goes with its own.
    function leave(r) {
        const plan = JSON.parse(coreObject.leavePlan(JSON.stringify({ key: r.key, mode: r.mode }),
            sheetState?.key ?? -1, replyState?.key ?? -1,
            JSON.stringify(windows.map(w => w.state?.key ?? -1)), !!stage))
        sends.detach(r.key)
        if (plan.sheet) {
            sheetState = null
            if (plan.sheetQuiet) sheet.leaveQuietly()
            else sheet.close()
        }
        if (plan.reply) {
            replyState = null
            replyLeft(r.state.message)
        }
        // A window stays with its toast until the message leaves.
        if (plan.windowIndex >= 0) keepSentWindow(windows[plan.windowIndex], r.outbox)
    }
    // Undo brought back send `r`, which folded away from its box or its sheet: the composition is
    // there again with the caret at its end, with no motion of its own and no focus yet (the stage
    // unfolds it and gives it the focus as it lands). The composer that holds it, or null after
    // Send and archive: the reply then waits for its thread to come back (openingReply).
    function restoreSend(r) {
        const plan = JSON.parse(coreObject.restoreSendPlan(JSON.stringify(r ? {
            state: r.state ?? null, archived: !!r.archived
        } : null)))
        if (plan.action === "waitReply") {
            openingReply = plan.state
            replyLoadDeadline.restart()
            return null
        }
        restoringSend = true
        const state = restored(plan.state)
        restoringSend = false
        return hostWhere(s => s.key === state.key)
    }
    property bool restoringSend: false
    // The send of a composition that its composer still holds did not go (refused, or taken back
    // before its ack): the composer is the person's again. A reply whose thread went (J, K)
    // waits as its draft line.
    function resume(r) {
        const plan = coreObject.resumeSendPlan(replyState?.key ?? -1, r.key,
            replyState?.message ?? -1, JSON.stringify(threadMessages), sendFactsJson, message)
        if (plan === "focus") focusReply()
        else if (plan === "close") closeReply(false)
    }
    // A send that left or came back: the toasts about it have nothing to undo any more.
    function closeToastsAbout(outbox) {
        if (outbox < 0) return
        for (const slot of [flow].concat(windowPool)) {
            if (slot.waitingToast?.options.outbox === outbox) slot.waitingToast = null
            if (slot.toastOutbox === outbox && slot.toast.visible) slot.toast.close()
        }
    }
    // The main window shows: a pill moved there is seen.
    function mainShows() {
        const w = Window.window
        return !!w && w.visible && w.visibility !== Window.Minimized
    }
    // View on a Sent pill opens Sent; Open Outbox on a pill whose send did not go opens the Outbox.
    signal viewSentRequested(var record)
    signal outboxRequested()
    // What the pill of send `r` says for `target` (SendPillMotion takes it there): { message, icon,
    // action, kbd, tone, undo, act }. `act` runs the action, and Z runs it too when `undo`.
    function pillContent(r, target) {
        const subject = title(r.state)
        const slot = r.slot
        const info = JSON.parse(coreObject.pillKind(
            JSON.stringify({ account: r.account, state: { subject: r.state?.subject ?? "" } }),
            String(target ?? ""), slot === flow, JSON.stringify(accounts)))
        const undo = via => flow.undo(r.outbox, slot, via ?? "toast")
        if (info.kind === "queued")
            return { message: qsTr("Queued “%1” until you are back online").arg(subject), icon: "clock",
                     action: qsTr("Undo"), kbd: Keymap.hint("app.undo"), tone: "", undo: true, act: undo }
        if (info.kind === "failed")
            // The main window's pill opens the Outbox, where the send waits; a compose window's
            // gives its form back there.
            return { message: qsTr("%1 rejected “%2”").arg(info.provider).arg(subject), icon: "alert",
                     action: slot === flow ? qsTr("Open Outbox") : qsTr("Edit"), kbd: "", tone: "error", undo: false,
                     act: slot === flow ? () => flow.outboxRequested() : () => editInWindow(slot, r) }
        if (info.kind === "delivered")
            // A compose window goes once its send has left: its pill has no View.
            return { message: qsTr("Sent “%1”").arg(subject), icon: "check", action: slot === flow ? qsTr("View") : "",
                     kbd: "", tone: "", undo: false, act: () => {
                         slot.toast.close()
                         flow.viewSentRequested(r)
                     } }
        return { message: qsTr("Sending “%1”").arg(subject), icon: "send", action: "", kbd: "", tone: "",
                 undo: false, act: null }
    }
    // Who answers for an Account's mail, in "Gmail rejected …".
    function providerOf(id) {
        return coreObject.providerOf(typeof id === "number" ? id : -1, JSON.stringify(accounts))
    }
    // Edit on a compose window's error pill: the pill goes at once, and the window waits for its
    // form (the pill's close does not end the window's send).
    function editInWindow(win, r) {
        win.undoing = true
        win.toast.quietClose()
        undo(r.outbox, win, "toast")
    }
    // The pill of `slot` says `content` about send `r`: in place, heard once, or, closed, it opens
    // with no motion (SendPillMotion brings it in). The main window's error pill lives as an error
    // toast does (10 s, held by the pointer or the focus; Esc and its action close it); a compose
    // window keeps its own until Edit or its close.
    function retextSlot(slot, r, content) {
        const toast = slot.toast
        slot.pillShown = true
        slot.toastOutbox = r.outbox
        slot.toastAction = content.action !== "" ? content.act : null
        slot.undoAction = content.undo ? content.act : null
        slot.toastDismiss = null
        toast.countdown = false
        toast.countdownLeft = -1
        // Only a countdown waits for the quit question.
        toast.held = false
        toast.errorLine = content.tone === "error"
        // The tone first: an error's lifetime starts with the pill's own (sendRecord false).
        toast.tone = content.tone
        toast.sendRecord = content.tone !== "error" || slot !== flow
        if (toast.visible) {
            toast.retext(content.message, content.icon, content.action, content.tone, content.kbd)
            return
        }
        toast.message = content.message
        toast.icon = content.icon
        toast.action = content.action
        toast.kbd = content.kbd
        toast.quietOpen()
    }
    // A compose window that shows its send's failure closes: the failure waits for the main
    // window's failure toasts.
    function handFailure(win) {
        const plan = JSON.parse(coreObject.failureHand(JSON.stringify(outbox), win.sentOutbox, JSON.stringify(pendingFailures)))
        if (!plan.queued) return
        pendingFailures = plan.pending
        showNextFailure()
    }

    // Persist both editors before the window can go away. A send that left its composer and whose
    // ack has not come counts too: the flush ran every Send asked before it.
    function mayQuit() {
        if (quitting) return true
        // Here too: a close of the main window can end the app with no quit flow after this.
        leaving()
        const plan = coreObject.quitPlan(false, flushDrafts(), outbox.length, sends.unackedWaiting)
        if (plan === "allow") return true
        if (plan === "refuse") return false
        sends.holdForQuit()
        quitDialog.open()
        return false
    }
    function quit() {
        leaving()
        // Before the flush: its wait for the engine also runs the releases.
        sends.releaseQuitHolds()
        if (!flushDrafts()) return
        quitting = true
        window.close()
        // Closing ends the app only when the window shows. Hidden in the background (the tray),
        // or never shown (a start at login), the window closes without ending it, so the host
        // window ends the app. An open warning closes first: Qt crashes when it deletes a window
        // while a dialog that had focus is still in its exit transition.
        if (!quitDialog.visible)
            quitRequested()
        else {
            quitAfterDialog = true
            quitDialog.close()
        }
    }
    // "Send now and quit" stops: the dialog stays open for another choice.
    function stopQuit() {
        sendingNow = false
        quitWhenSent = false
    }
    function checkQuit() {
        const plan = coreObject.checkQuitPlan(quitWhenSent, JSON.stringify(outbox),
            JSON.stringify(failuresWhenQuitting), sends.unackedWaiting)
        if (plan === "stop") stopQuit()
        else if (plan === "quit") quit()
    }
    onOutboxChanged: {
        if (noticesReady) refreshFailures()
        checkQuit()
    }

    // Failed sends survive a restart. Read them from the same snapshot as the Outbox
    // badge so recovery works whether the workspace or the database is ready first.
    function refreshFailures() {
        const plan = JSON.parse(coreObject.failureRefreshPlan(JSON.stringify(outbox),
            JSON.stringify(previousFailures), JSON.stringify(pendingFailures),
            JSON.stringify(sends.records.map(r => r.outbox)), sendingNow || quitWhenSent,
            toast.visible && toast.error, toastOutbox))
        previousFailures = plan.previous
        // A send of this run shows its own failure, in its card or its pill (SendStage).
        pendingFailures = plan.pending
        if (plan.stopQuit) {
            stopQuit()
            quitDialog.close()
        }
        if (plan.closeToast) toast.close()
        else showNextFailure()
    }

    function openFailedMessage(id) {
        const plan = JSON.parse(coreObject.failureOpen(JSON.stringify(outbox), id,
            JSON.stringify(pendingFailures), toast.visible && toast.error, toastOutbox))
        if (!plan.found) return
        pendingFailures = plan.pending
        if (plan.closeToast) toast.close()
        else if (plan.show) showFailure(plan.item)
    }

    function reopenFailures() {
        pendingFailures = JSON.parse(coreObject.failureReopen(JSON.stringify(outbox), toastOutbox)).pending
        showNextFailure()
    }

    function showNextFailure() {
        const plan = JSON.parse(coreObject.failureNext(canShowFailures,
            JSON.stringify(pendingFailures), toast.visible && toast.error))
        if (!plan.show) return false
        pendingFailures = plan.pending
        showFailure(plan.item)
        return true
    }

    function showFailure(item, slot = flow) {
        showToast({
            message: qsTr("“%1” · %2").arg(item.subject || qsTr("No subject")).arg(item.reason),
            tone: "error", action: qsTr("Edit draft"), outbox: item.id
        }, () => undo(item.id, slot), slot)
    }

    // A reply stays with its thread: opening another thread keeps it and closes it.
    onThreadMessagesChanged: {
        const plan = JSON.parse(coreObject.threadChangePlan(JSON.stringify(replyState ?? null),
            JSON.stringify(closedReply ?? null), JSON.stringify(threadMessages), sendFactsJson, message))
        if (plan.closeReply) closeReply(false)
        if (plan.clearClosed) closedReply = null
    }
    onMessageChanged: if (coreObject.openingReplyReady(JSON.stringify(openingReply ?? null), threadId, message))
        finishOpeningReply()
    // A hidden editor must not keep the focus: it would take the keys of the shortcuts.
    onReplyingChanged: if (!replying && replyEditor.editor.activeFocus) forceActiveFocus()

    KeyAction { action: "mail.compose"; enabled: !flow.inlineEditing && !flow.menusOpen && !sheet.visible; onActivated: flow.newMessage("shortcut") }
    KeyAction { action: "mail.reply"; enabled: !flow.inlineEditing && !flow.menusOpen && flow.message >= 0 && !sheet.visible; onActivated: flow.replyByKey(false) }
    KeyAction { action: "mail.replyAll"; enabled: (flow.defaultReplyAll || flow.replyEditor.canReplyAll) && !flow.inlineEditing && !flow.menusOpen && flow.message >= 0 && !sheet.visible; onActivated: flow.replyByKey(true) }
    KeyAction { action: "mail.replyList"; enabled: !flow.replyFocused && !flow.menusOpen && flow.message >= 0 && !sheet.visible; onActivated: flow.replyToList() }
    KeyAction { action: "mail.forward"; enabled: !flow.inlineEditing && !flow.menusOpen && flow.message >= 0 && !sheet.visible; onActivated: flow.forward() }
    // Z: the toast's undo, else a send that counts down or is on its way, also with no toast.
    // Never while a text takes the key (the MessageStack rule).
    KeyAction {
        action: "app.undo"
        enabled: !sheet.visible && !flow.menusOpen
                 && (flow.Window.activeFocusItem?.cursorPosition === undefined || flow.Window.activeFocusItem?.readOnly === true)
                 && ((flow.undoAction !== null && flow.toast.visible) || flow.sends.undoable !== null)
        onActivated: flow.undoByKey()
    }

    Connections {
        target: Composer

        function onDraftOpened(json, asked) {
            const plan = JSON.parse(coreObject.draftOpenedPlan(JSON.stringify(flow.discarding),
                JSON.stringify(flow.awaiting), String(asked), json, JSON.stringify(flow.accounts)))
            flow.discarding = plan.discarding
            // Discard on a draft's card or line.
            if (plan.action === "discard") {
                flow.discard(plan.state)
                return
            }
            // A server draft's card, or a saved draft's line or card.
            if (plan.awaitingCleared) flow.awaiting = null
            flow.openSaved(plan.state, plan.inWindow)
        }
        function onDraftOpenFailed(text, asked) {
            if (!flow.takeDiscarding(asked) && flow.awaits(asked)) flow.awaiting = null
            flow.notify(text)
        }
        // A stored image of a composition, as a file the editor shows (showInline).
        function onDraftFilePrepared(draftId, fileId, path, error) {
            const key = JSON.stringify([draftId, fileId])
            const id = flow.imageRequests[key]
            if (id === undefined) return
            delete flow.imageRequests[key]
            const host = flow.hostWhere(s => s.draftId === draftId)
            if (error || !host) return
            const url = Format.fileUrl(path)
            flow.editorOf(host).format.addImage(id, url)
            const file = (flow.stateOf(host).inlineFiles ?? []).find(f => f.contentId === id)
            if (file && !file.original) flow.pastedImages[id] = { sourceUrl: url, name: file.name }
        }
        function onQuoteLoaded(kind, message, html, text) {
            const key = kind + ":" + message
            const selection = kind === "selection"
            if ((html || text) && !selection) flow.quotes[key] = { html, text }
            const waiting = flow.quoteWaiting
            if (!waiting || waiting.kind !== kind) return
            const host = flow.hostWhere(s => s.draftId === waiting.draftId)
            const state = flow.stateOf(host)
            if (!state || state.message !== message || !flow.canUnfold(state) || (!selection && flow.quoteKind(state) !== kind)) return
            flow.quoteWaiting = null
            // A selection of nothing but white space: the usual folded quote stays.
            if (selection) {
                if (html || text) flow.insertQuote(host, { html, text }, "selection")
                Qt.callLater(() => textEditor.openNew(waiting.draftId))
            }
            else if (flow.quotes[key]) flow.insertQuote(host, flow.quotes[key])
            else flow.notify(qsTr("Mailbox could not show the quoted text. Try again"), flow.slotOf(host))
        }
        function onDraftFileProgress(id, fileId, name, progress) {
            const host = flow.hostWhere(s => s.draftId === id)
            const state = host ? flow.stateOf(host) : null
            const plan = JSON.parse(coreObject.draftFileProgress(JSON.stringify(state ?? null),
                String(fileId ?? ""), String(name ?? ""), progress))
            if (!plan.changed) return
            flow.hydrating = true
            flow.setState(host, plan.state)
            flow.hydrating = false
        }
        function onDraftFilesSaved(id, version, json, notice) {
            if (version !== flow.versions[id]) return
            const saved = JSON.parse(json)
            flow.hydrating = true
            const host = flow.hostWhere(s => s.draftId === id)
            if (host)
                flow.setState(host, JSON.parse(coreObject.mergeSavedFiles(
                    JSON.stringify(flow.stateOf(host) ?? null), json)))
            if (flow.closedReply?.draftId === id)
                flow.closedReply = JSON.parse(coreObject.mergeSavedFiles(
                    JSON.stringify(flow.closedReply), json))
            flow.hydrating = false
            if (saved.warning) flow.notify(saved.warning, flow.slotOf(host))
            else if (notice) flow.showToast({message: notice}, null, flow.slotOf(host))
        }
        function onDraftSaved(id, version) {
            if (version !== flow.versions[id]) return
            const removed = flow.writes[id]?.remove
            delete flow.writes[id]
            for (const writer of flow.hosts().map(flow.writerOf)) {
                if (writer.state?.draftId === id && !writer.dirty)
                    writer.statusText = removed ? "" : qsTr("Draft saved")
            }
        }
        function onDraftFailed(id, version, text) {
            if (flow.versions[id] !== version) return
            let open = false
            for (const writer of flow.hosts().map(flow.writerOf)) {
                if (writer.state?.draftId !== id) continue
                writer.failed = true
                writer.statusText = text
                open = true
            }
            if (!open) {
                const write = flow.writes[id]
                flow.showToast({message: text, tone: "error", action: qsTr("Retry")}, () => {
                    if (write && version === flow.versions[id]) flow.submit(write.state, write.remove)
                })
            }
        }
        // The original's text is here, and its files are on their way: a reply can leave.
        function onOriginalText(message) {
            for (const host of flow.hosts()) {
                const state = flow.stateOf(host)
                const next = JSON.parse(coreObject.originalTextState(JSON.stringify(state ?? null), message))
                if (!next) continue
                flow.hydrating = true
                flow.setState(host, next)
                flow.hydrating = false
                flow.loadQuote(next)
            }
        }
        // The original's files arrive after the composer opens (loadOriginal). The images its HTML
        // shows go with the quoted HTML and have no chip; a forward gets the others as chips.
        function onOriginalFiles(message, json, forwardError, replyError) {
            delete flow.originalsAsked[message]
            for (const host of flow.hosts()) {
                const state = flow.stateOf(host)
                const decision = JSON.parse(coreObject.originalFilesDecision(
                    JSON.stringify(state ?? null), message, json, forwardError, replyError,
                    host === flow.replyEditor && !!flow.replyEditor.quoteMissing))
                if (decision.action === "skip") continue
                if (decision.notify) flow.notify(decision.notify, flow.slotOf(host))
                const next = decision.state
                flow.hydrating = true
                flow.setState(host, next)
                flow.hydrating = false
                if (!decision.files) continue
                flow.loadQuote(next)
                // The saved draft has the original's text from now on.
                if (decision.filesEmpty) {
                    if (flow.revision(next) > 0) flow.writerOf(host).edit()
                    continue
                }
                // An unfolded quote shows the images now.
                flow.showInline(flow.editorOf(host), next)
                flow.changeFiles(next, next.attachments ?? [], next.nextFilePos ?? 0)
            }
        }
        function onMessageAttached(message, json, error) {
            const plan = JSON.parse(coreObject.attachedAwaiting(JSON.stringify(flow.awaiting ?? null), message))
            if (!plan.match) return
            flow.awaiting = null
            if (error) {
                flow.notify(error)
                return
            }
            flow.show(JSON.parse(coreObject.attachedState(json, message, plan.inWindow,
                flow.nextKey++, Composer.newDraftId(), flow.plainByDefault())))
        }
        function onStarted(json) {
            const s = JSON.parse(json)
            const context = {
                accountsJson: JSON.stringify(flow.accounts),
                lastFrom: settings.lastFrom,
                threadAccount: flow.threadAccount,
                threadId: flow.threadId,
                key: flow.nextKey,
                plainDefault: flow.plainByDefault(),
                replyStateJson: JSON.stringify(flow.replyState ?? null),
                replyFieldsJson: flow.replyState ? JSON.stringify(flow.replyFields(false)) : "null"
            }
            const plan = JSON.parse(coreObject.startedPlan(
                JSON.stringify(flow.awaiting), json, JSON.stringify(context)))
            if (plan.action === "ignore") return
            flow.awaiting = null
            if (plan.action === "clear") return
            if (plan.action === "move") {
                flow.moveReply(plan.state, plan.moving)
                return
            }
            flow.nextKey++
            const draftId = Composer.newDraftId()
            plan.state.draftId = draftId
            flow.show(plan.state)
            // Text selected in the reader: the reply quotes only it, in its text.
            if (plan.quoteSelection) {
                flow.quoteWaiting = { draftId, kind: "selection" }
                Composer.loadSelectionQuote(s.message, plan.selection)
            } else {
                // "Write every message in <editor>": once the composer shows (after the quote).
                Qt.callLater(() => textEditor.openNew(draftId))
            }
        }
        // Each send's ack goes to its record; an earlier run's send is not this flow's.
        function onSent(key, outbox, offline, sendAtMs) {
            const r = flow.sends.acked(key, outbox, sendAtMs)
            if (!r)
                return
            // A failure that came before the ack shows through the send, once.
            flow.pendingFailures = flow.pendingFailures.filter(m => m.id !== outbox)
            const from = flow.senderOf(r.state)
            if (from)
                settings.lastFrom = from.address
            const plan = JSON.parse(coreObject.sentPlan(JSON.stringify({
                mode: r.mode, undoing: !!r.undoing, undoMs: r.undoMs ?? 0,
                thread: r.thread ?? -1, options: { archive: !!r.options?.archive }
            }), !!flow.stage))
            // Undo was asked before the ack, or the stage lets the composer go as it folds the
            // send into its pill (a window shows its own pill).
            if (plan.action !== "show")
                return
            flow.leave(r)
            const slot = r.slot
            if (plan.archive) {
                flow.sends.markArchived(key)
                flow.archiveRequested(plan.thread)
            }
            // Undo works until it leaves, also offline.
            if (plan.showToast === "later") {
                flow.showToast({ message: qsTr("Mailbox sends it %1 when it is open").arg(Format.sendTime(r.options.at.getTime() / 1000, false)),
                                 icon: "clock", action: qsTr("Undo"), kbd: Keymap.hint("app.undo"), undo: true, outbox: outbox },
                               via => flow.undo(outbox, slot, via ?? "toast"), slot)
            } else if (plan.showToast === "sending") {
                flow.showToast({ message: qsTr("Sending “%1”").arg(flow.title(r.state)), icon: "send" }, null, slot)
                flow.sends.markShown(key, plan.mark)
            } else {
                flow.showPill(r)
                flow.sends.markShown(key, plan.mark)
            }
        }
        // A scheduled reply that someone answered first is a draft again.
        function onRepliedFirst(outbox, subject, name) {
            const r = flow.sends.recordOf(outbox)
            if (r) flow.sends.release(r.key)
            flow.showToast({ message: qsTr("“%1” went back to Drafts: %2 replied").arg(subject.trim() || qsTr("No subject")).arg(name),
                             icon: "pencil" })
        }
        function onRefused(key, text) {
            const r = flow.sends.refused(key, text)
            if (r) flow.resume(r)
            // A compose window that closed before the ack says nothing more: the main window does.
            const slot = r?.slot ?? flow.slotOf(flow.hostWhere(s => s.key === key))
            flow.notify(text, slot !== flow && !slot.visible ? flow : slot)
            // The quit question counted this send. With nothing left to send, it asks nothing,
            // and a quit from the system gets its answer.
            if (coreObject.refusedRejectDialog(flow.quitDialog.visible, flow.quitDialog.busy,
                    flow.outbox.length, flow.sends.unackedWaiting))
                flow.quitDialog.reject()
            flow.checkQuit()
        }
        function onUndone(outbox, json) {
            const end = flow.sends.undone(outbox, json)
            const r = end.record
            const plan = JSON.parse(coreObject.undoPlan(JSON.stringify(r ? {
                state: r.state ?? null, archived: !!r.archived, thread: r.thread ?? -1,
                detached: !!r.detached, mode: r.mode ?? "", origin: r.origin ?? ""
            } : null), json, String(end.via ?? ""), flow.nextKey, !!flow.stage))
            // Undo from elsewhere (the Outbox, another toast): a toast about it goes too. A send
            // that folded opens back from its pill.
            if (plan.closeToasts) flow.closeToastsAbout(outbox)
            if (plan.archiveUndone) flow.archiveUndone(plan.archiveThread)
            if (plan.nextKeyIncrement) flow.nextKey++
            if (plan.action === "discard") {
                if (plan.release) flow.sends.release(r.key)
                flow.discard(plan.state)
                return
            }
            // Undo opens a draft and cancels a pending quit.
            if (plan.stopQuit && flow.quitDialog.visible) {
                flow.stopQuit()
                flow.quitDialog.close()
            }
            // Taken back before its ack: its composer still holds it.
            if (plan.action === "resume") {
                if (plan.release) flow.sends.release(r.key)
                flow.resume(r)
                return
            }
            // The stage gives it back to its composer as the pill opens back into it.
            if (plan.action === "waitUnfold")
                return
            // The thread comes back first: the reply opens in it when it shows again.
            if (plan.action === "waitThread") {
                flow.openingReply = plan.state
                replyLoadDeadline.restart()
            } else
                flow.restored(plan.state)
            if (plan.release) flow.sends.release(r.key)
        }
        function onUndoFailed(outbox, text) {
            const r = flow.sends.undoFailed(outbox)
            // Too late for an Undo asked before the ack: the send goes on without its composer.
            if (r?.undoing && !r.detached) flow.leave(r)
            // A window that sent it says so, and goes when its toast closes.
            const index = coreObject.undoFailedWindow(JSON.stringify(flow.windowPool.map(w => w.sentOutbox)), outbox)
            const win = index >= 0 ? flow.windowPool[index] : null
            if (win) win.undoing = false
            flow.notify(text, win ?? flow)
        }
        function onSentNow() {
            if (!flow.sendingNow)
                return
            flow.sendingNow = false
            flow.quitWhenSent = true
            flow.checkQuit()
        }
        function onSendNowFailed() {
            if (flow.sendingNow) {
                flow.stopQuit()
                flow.quitDialog.close()
                flow.notify(qsTr("Mailbox could not send all queued messages. Check the Outbox and try again"))
            }
        }
        // It left Mailbox: a send of this run ends through its record, and the toasts about any
        // other one close here.
        function onDelivered(outbox) {
            if (!flow.sends.delivered(outbox)) flow.closeToastsAbout(outbox)
        }
    }

    Connections {
        target: flow.toast
        function onActionClicked() { flow.toastActed(flow) }
        function onDismissed() { flow.toastDismissedIn(flow) }
        function onAboutToHide() {
            flow.toastClosing = true
            flow.toastLeaves(flow)
        }
        function onClosed() { flow.toastClosedIn(flow) }
    }

    Connections {
        target: flow.window
        enabled: !flow.windowHandlesClose
        ignoreUnknownSignals: true
        function onClosing(close) { close.accepted = flow.mayQuit() }
    }

    Binding { target: flow.replyEditor; property: "attachments"; value: flow.filesOf(flow.replyState) }
    Binding { target: flow.replyEditor; property: "senders"; value: flow.senders }
    Binding { target: flow.replyEditor; property: "fromAddress"; value: flow.senderOf(flow.replyState)?.address ?? "" }
    Binding { target: flow.replyEditor; property: "canAttach"; value: !!flow.replyState && flow.replyState.account >= 0 }
    Binding { target: flow.replyEditor; property: "canSendAndArchive"; value: flow.canSendAndArchive(flow.replyState) }
    Binding { target: flow.replyEditor; property: "canSend"; value: !flow.fileStatus(flow.replyState) && flow.hasRecipient(flow.replyState, flow.replyEditor?.recipientEditor) }
    onReplyEditorChanged: if (replyEditor) {
        replyEditor.pasteAttachment = () => flow.pasteFiles(flow.replyState)
        replyEditor.cleanHtml = html => Composer.cleanHtml(html)
        replyEditor.spelling = Spelling
    }
    Binding { target: flow.replyEditor; property: "formatBarShown"; value: settings.replyFormatBar }
    Connections {
        target: flow.replyEditor
        function onFormatBarShownChanged() { settings.replyFormatBar = flow.replyEditor.formatBarShown }
    }
    Binding { target: flow.replyEditor; property: "status"; value: replyWriter.failed ? replyWriter.statusText : flow.fileStatus(flow.replyState) || replyWriter.statusText }
    Binding { target: flow.replyEditor; property: "statusError"; value: replyWriter.failed }
    Binding { target: flow.replyEditor; property: "recipients"; value: flow.replyState?.recipients ?? [] }
    Binding { target: flow.replyEditor; property: "to"; value: (flow.replyState?.recipients ?? []).filter(r => r.field !== "bcc").map(r => r.name) }
    Binding { target: flow.replyEditor; property: "quoteFolded"; value: flow.canUnfold(flow.replyState) }
    Binding { target: flow.replyEditor; property: "signatureBlock"; value: flow.blockOf(flow.replyState) ? replyBlock : null }
    Binding { target: flow.replyEditor; property: "signatureBelow"; value: flow.blockOf(flow.replyState)?.below ?? false }
    Component {
        id: sheetBlock
        ComposeSignature {
            stored: JSON.stringify(flow.blockOf(flow.sheetState)?.stored ?? null)
            onEditClicked: flow.editSignature(false)
            onRemoveClicked: flow.removeSignature(false)
        }
    }
    Component {
        id: replyBlock
        ComposeSignature {
            stored: JSON.stringify(flow.blockOf(flow.replyState)?.stored ?? null)
            onEditClicked: flow.editSignature(true)
            onRemoveClicked: flow.removeSignature(true)
        }
    }
    Binding { target: flow.replyEditor; property: "forwarded"; value: flow.replyState ? flow.forwardedOf(flow.replyState.message) : "" }
    Binding {
        target: flow.replyEditor
        property: "suggestions"
        value: flow.suggest(flow.replyEditor.recipientEditor.activeText, flow.replyState)
    }

    Binding { target: flow.replyEditor; property: "canMore"; value: true }
    // Send was pressed and the app has not taken the send yet: the box takes no input and looks as
    // it was, and Send shows a spinner if it waits.
    Binding { target: flow.replyEditor; property: "inert"; value: flow.sends.submitting(flow.replyState?.key) }
    Binding { target: flow.replyEditor?.sendButton ?? null; property: "submitting"; value: flow.sends.submitting(flow.replyState?.key) }
    // The text in the person's own editor (TextEditorFlow).
    Binding { target: flow.replyEditor; property: "canUseEditor"; value: textEditor.on }
    Binding { target: flow.replyEditor; property: "bodyLocked"; value: textEditor.locked(flow.replyState) }
    Binding { target: flow.replyEditor; property: "sendReason"; value: flow.sendReason(flow.replyState) }
    Binding { target: flow.replyEditor; property: "notice"; value: textEditor.notice(flow.replyState) }
    Binding { target: flow.replyEditor; property: "noticeTone"; value: textEditor.noticeTone(flow.replyState) }
    Binding { target: flow.replyEditor; property: "noticeIcon"; value: textEditor.noticeIcon(flow.replyState) }
    Binding { target: flow.replyEditor; property: "noticeAction"; value: textEditor.noticeAction(flow.replyState) }
    Connections {
        target: flow.replyEditor
        function onEditorRequested() { textEditor.requestIn(true) }
        function onNoticeActionClicked() { textEditor.act(true) }
    }
    Binding { target: flow.replyEditor; property: "snippets"; value: flow.snippetRows }
    // The draft the More menu and Share times work on: the reply, the sheet or a window's form.
    // The sheet is a popup, not an Item.
    property QtObject bookingEditor: null
    // "Set up booking…" from a draft: Settings › Booking, then back to it (`reply`: its first
    // recipient's first name).
    signal bookingSetupRequested(string reply)
    function bookingMenu() { return popups.bookingMenu() }
    // The palette's booking commands, and "Back to your reply" after a setup.
    function insertBookingLink(eventType, via = "palette") {
        const editor = flow.replyEditor ?? sheet
        const menu = bookingMenu()
        menu.insert = text => editor.insertText(text)
        menu.insertLink(eventType)
    }
    function shareBookingTimes(via = "palette") {
        if (flow.replyState && flow.replyEditor) return openShareTimes(flow.replyEditor, via)
        newMessage()
        Qt.callLater(() => openShareTimes(sheet, via))
    }
    // `via`: the path that opened it, counted when its times go in (the draft's own when left out).
    function openShareTimes(editor, via) {
        bookingEditor = editor
        const loader = popupsOf(editor).shareTimes
        loader.active = true
        loader.item.via = via ?? pathOf(editor)
        loader.item.open()
    }
    // The composer's More menu: each booking link it puts in the draft counts as a share.
    function openBookingMenu(anchor, editor) {
        bookingEditor = editor
        const menu = popupsOf(editor).bookingMenu()
        menu.insert = text => {
            editor.insertText(text)
        }
        menu.openFrom(anchor)
    }
    // "Send your link in a message": a new message with `text`.
    function newMessageWithText(text) {
        newMessage()
        Qt.callLater(() => sheet.insertText(text))
    }

    Connections {
        target: flow.replyEditor
        function onMoreClicked(anchor) { flow.openBookingMenu(anchor, flow.replyEditor) }
        function onFromChanged(address) { flow.chooseFrom(true, address) }
        function onAttachClicked() { flow.chooseFiles(flow.replyState) }
        function onFilesDropped(urls) { if (flow.replyState) flow.addFiles(flow.replyState.draftId, urls) }
        function onAttachmentOpened(i) { flow.previewFile(flow.replyState, flow.replyEditor, i) }
        function onAttachmentOpenExternal(i) { popups.fileViewer.openFile(flow.filesOf(flow.replyState)[i]) }
        function onAttachmentRemoved(i) { flow.removeFile(flow.replyState, i) }
        function onRecipientEntered(text, field) { flow.editRecipients(true, JSON.parse(Composer.recipients(text)), field) }
        function onSuggestionAccepted(index, field) { flow.acceptPerson(true, flow.replyEditor.suggestions[index], field) }
        function onRecipientRemoved(index) { flow.editRecipients(true, [], "", index) }
        function onSendClicked() { if (flow.workspaceActive) flow.send(flow.replyFields(), { via: "reply_box" }) }
        function onSendLaterChosen(when) { if (flow.workspaceActive) flow.send(flow.replyFields(), { at: when, via: "reply_box" }) }
        function onSendAndArchiveClicked() { if (flow.workspaceActive) flow.send(flow.replyFields(), { archive: true, via: "reply_box" }) }
        function onCloseRequested() { flow.closeReply() }
        function onDiscardClicked() { flow.discardReply() }
        function onPopOutClicked() { flow.popOut(flow.replyEditor) }
        function onQuoteOpened() { flow.openQuote(true) }
        function onSnippetChosen(index, from, to) { flow.insertSnippet(true, index, from, to) }
        function onImagesDropped(urls, position) { flow.addImages(true, urls, position) }
        function onModeChanged() { flow.switchMode(true, flow.replyEditor.mode) }
    }

    ComposeSheet {
        id: sheet

        readonly property var sender: flow.sheetState ? flow.account(flow.sheetState.account) : null

        status: flow.sheetState && !sender ? qsTr("Choose a From account to save and send.") : sheetWriter.failed ? sheetWriter.statusText : flow.fileStatus(flow.sheetState) || sheetWriter.statusText
        statusError: sheetWriter.failed
        onSubjectChanged: sheetWriter.edit()
        attachments: flow.filesOf(flow.sheetState)
        canAttach: !!sender
        pasteAttachment: () => flow.pasteFiles(flow.sheetState)
        cleanHtml: html => Composer.cleanHtml(html)
        spelling: Spelling
        formatBarShown: settings.sheetFormatBar
        onFormatBarShownChanged: settings.sheetFormatBar = formatBarShown
        onAttachClicked: flow.chooseFiles(flow.sheetState)
        canMore: true
        onMoreClicked: anchor => flow.openBookingMenu(anchor, sheet)
        canUseEditor: textEditor.on
        onEditorRequested: textEditor.requestIn(false)
        bodyLocked: textEditor.locked(flow.sheetState)
        sendReason: flow.sendReason(flow.sheetState)
        notice: textEditor.notice(flow.sheetState)
        noticeTone: textEditor.noticeTone(flow.sheetState)
        noticeIcon: textEditor.noticeIcon(flow.sheetState)
        noticeAction: textEditor.noticeAction(flow.sheetState)
        onNoticeActionClicked: textEditor.act(false)
        onFilesDropped: urls => { if (flow.sheetState) flow.addFiles(flow.sheetState.draftId, urls, "drag") }
        onImagesDropped: (urls, position) => flow.addImages(false, urls, position)
        quoteFolded: flow.canUnfold(flow.sheetState)
        quoteLabel: flow.sheetState?.kind === "forward" ? qsTr("Show forwarded message") : qsTr("Show quoted text")
        onQuoteOpened: flow.openQuote(false)
        signatureBlock: flow.blockOf(flow.sheetState) ? sheetBlock : null
        signatureBelow: flow.blockOf(flow.sheetState)?.below ?? false
        onAttachmentOpened: i => flow.previewFile(flow.sheetState, sheet, i)
        onAttachmentOpenExternal: i => popups.fileViewer.openFile(flow.filesOf(flow.sheetState)[i])
        onAttachmentRemoved: i => flow.removeFile(flow.sheetState, i)
        canSend: !!sender && !flow.fileStatus(flow.sheetState) && flow.hasRecipient(flow.sheetState, recipientEditor)
        canSendAndArchive: flow.canSendAndArchive(flow.sheetState)
        onPopOutClicked: flow.popOut(sheet)
        modes: flow.modesOf(flow.sheetState)
        mode: flow.sheetState?.kind ?? ""
        onModeChosen: mode => flow.switchMode(false, mode)
        snippets: flow.snippetRows
        onSnippetChosen: (index, from, to) => flow.insertSnippet(false, index, from, to)
        accounts: flow.senders
        fromAddress: flow.senderOf(flow.sheetState)?.address ?? ""
        recipients: flow.sheetState ? flow.sheetState.recipients : []
        inert: flow.sheetState !== null && flow.sends.submitting(flow.sheetState.key)
        sendButton.submitting: inert

        suggestions: flow.suggest(recipientEditor.activeText, flow.sheetState)
        onSuggestionAccepted: (index, field) => flow.acceptPerson(false, suggestions[index], field)
        onRecipientEntered: (text, field) => flow.editRecipients(false, JSON.parse(Composer.recipients(text)), field)
        onRecipientRemoved: index => flow.editRecipients(false, [], "", index)
        onFromChanged: address => flow.chooseFrom(false, address)
        onSendClicked: if (flow.workspaceActive && !flow.sheetSuspended) flow.send(flow.sheetFields(), { via: "compose_sheet" })
        onSendLaterChosen: when => { if (flow.workspaceActive && !flow.sheetSuspended) flow.send(flow.sheetFields(), { at: when, via: "compose_sheet" }) }
        onSendAndArchiveClicked: if (flow.workspaceActive && !flow.sheetSuspended) flow.send(flow.sheetFields(), { archive: true, via: "compose_sheet" })
        onDiscardClicked: {
            const state = flow.sheetFields()
            flow.sheetState = null
            close()
            flow.discard(state)
        }
        // Esc, the close button or a click outside: the composition stays for the next open.
        onAboutToHide: {
            if (!flow.sheetState || flow.sheetSuspended) return
            flow.commitCompleteInputs(sheet.recipientEditor)
            const state = flow.sheetFields(false)
            sheetWriter.flush()
            flow.sheetState = null
            if (!flow.empty(state) && flow.account(state.account) && Composer.flushDrafts() === "")
                flow.showToast({message: qsTr("Draft saved"), action: qsTr("Open")}, () => flow.resumeDraft(state.draftId))
            else if (!flow.empty(state)) {
                flow.notify(flow.account(state.account) ? qsTr("Mailbox could not save your draft") : qsTr("Choose a From account to save this draft"))
                Qt.callLater(() => {
                    flow.show(state, true)
                    sheetWriter.failed = true
                    sheetWriter.statusText = qsTr("Mailbox could not save the draft")
                })
            }
        }
    }

    // Pop out: the composition of the sheet or the reply moves into a window of its own, with its
    // draft, its caret and the addresses still being typed. `close`: the sheet closes (false when
    // it shows another composition at once).
    function popOut(x, close = true) {
        const host = hostOf(x)
        const hostState = stateOf(host)
        const plan = JSON.parse(coreObject.popOutPlan(!!hostState,
            hostState ? sends.submitting(hostState.key) : false,
            host === sheet, host === replyEditor))
        if (!plan.allowed) return
        const state = Object.assign(fieldsOf(host, false), { cursor: editorOf(host).cursorPosition })
        writerOf(host).flush()
        if (host === replyEditor) {
            replyState = null
        } else {
            sheetState = null
            if (close) sheet.close()
        }
        openWindow(state)
    }
    // A closed window waits here for the next pop out: a window is never destroyed while the app
    // runs, so no popup in it can be in its exit transition when it goes.
    property var windowPool: []
    // A compose window closed (sent, discarded, or closed with its draft kept).
    signal windowClosed()
    function openWindow(state) {
        readSnippets()
        state = JSON.parse(coreObject.windowState(JSON.stringify(state ?? null), JSON.stringify(accounts)))
        // Undo of a send from a window opens it there again.
        const choice = JSON.parse(coreObject.windowPoolPlan(JSON.stringify(windowPool.map(w => ({
            draftId: w.state?.draftId ?? "", sentOutbox: w.sentOutbox ?? -1, empty: !w.state
        }))), state.draftId ?? ""))
        let win
        if (choice.index >= 0) {
            win = windowPool[choice.index]
            win.sentOutbox = -1
            win.undoing = false
            win.leaving = false
        } else {
            win = windowMaker.createObject(flow)
            windowPool = windowPool.concat([win])
        }
        hydrating = true
        win.state = state
        win.state = state = hydrate(win.form, state)
        windows = windows.concat([win])
        raiseWindow(win)
        win.form.focusFirst()
        if (state.cursor !== undefined) win.form.bodyEditor.cursorPosition = Math.min(state.cursor, win.form.bodyEditor.length)
        hydrating = false
        win.writer.reset(revision(state) > 0)
        if (!revision(state) && !empty(state)) win.writer.edit()
    }
    function raiseWindow(win) {
        win.show()
        // The offscreen platform (tests, captures) cannot raise a window, and says so.
        if (Qt.platform.pluginName !== "offscreen") win.raise()
        win.requestActivate()
    }
    function releaseWindow(win) {
        win.writer.reset(false)
        windows = windows.filter(w => w !== win)
        win.state = null
        win.hide()
        windowClosed()
    }
    // Sent from window `win`: it holds no composition any more, but stays, disabled, with the
    // sent message and its toast (Undo), until the toast closes or the person closes it.
    function keepSentWindow(win, outbox) {
        win.writer.reset(false)
        windows = windows.filter(w => w !== win)
        win.sentOutbox = outbox
    }
    // A window closed while its send counts down or leaves: the send's pill (its time left, Undo,
    // Z) moves to the main window. While the main window is hidden (the tray, the menu bar), a pill
    // there would not show: the send goes on with none, and its failure still reaches the person.
    function handOver(win) {
        const r = sends.recordOf(win.sentOutbox)
        const target = r ? sends.target(r) : ""
        const plan = JSON.parse(coreObject.handOverPlan(String(target ?? ""), mainShows()))
        if (!plan.move) return
        const moved = sends.moveSlot(r.key, flow)
        if (plan.present === "pill") showPill(moved)
        else flow.stage?.pills?.jump(moved, toast, "sending")
    }
    function finishSent(win) {
        win.sentOutbox = -1
        win.undoing = false
        win.state = null
        // A hidden window runs no exit transition: the toast closes first.
        if (win.toast.visible) {
            win.leaving = true
            win.toast.close()
            return
        }
        win.hide()
        windowClosed()
    }
    // Esc, the close button or the window's close: the draft stays, as for the sheet. A draft
    // that cannot be saved keeps its window open and says why.
    function closeWindow(win) {
        const plan = JSON.parse(coreObject.closeWindowPlan(JSON.stringify({
            sentOutbox: win.sentOutbox, hasState: !!win.state,
            submitting: !!win.state && sends.submitting(win.state.key),
            mainShows: mainShows()
        })))
        if (plan.action === "finishSent") {
            handFailure(win)
            handOver(win)
            finishSent(win)
            return
        }
        if (plan.action === "none") return
        // Its send waits for the app: no draft stays. Its pill (the countdown, Undo) comes in the
        // main window when that window shows, as for a window that closes during its countdown.
        // No composer holds it any more: an Undo before the ack opens it again.
        if (plan.action === "releaseSubmitting") {
            if (plan.moveSlot) sends.moveSlot(win.state.key, flow)
            sends.detach(win.state.key)
            releaseWindow(win)
            return
        }
        commitCompleteInputs(win.form.recipientEditor)
        const state = fieldsOf(win, false)
        win.writer.flush()
        const isEmpty = empty(state)
        const hasAccount = !isEmpty && !!account(state.account)
        const flushOk = !isEmpty && hasAccount ? Composer.flushDrafts() === "" : true
        const draftPlan = JSON.parse(coreObject.closeWindowDraftPlan(isEmpty, hasAccount, flushOk))
        if (draftPlan.action === "failed") {
            win.writer.failed = true
            win.writer.statusText = draftPlan.problem === "account"
                ? qsTr("Choose a From account to save this draft")
                : qsTr("Mailbox could not save the draft")
            return
        }
        releaseWindow(win)
        if (draftPlan.action === "saved")
            showToast({message: qsTr("Draft saved"), action: qsTr("Open")}, () => resumeDraft(state.draftId))
    }
    Component {
        id: windowMaker
        ComposeWindow {
            id: w
            readonly property alias writer: writer
            readonly property alias popups: windowPopups
            readonly property var sender: w.state ? flow.account(w.state.account) : null
            // Its toast's slot (see showToast).
            property var toastAction: null
            property var undoAction: null
            property var toastDismiss: null
            property real toastOutbox: -1
            property var waitingToast: null
            property bool toastClosing: false
            property bool pillShown: false
            property bool pillCovered: false
            // After a send from it: the Outbox Message its toast is about, while it stays; Undo
            // asked for it back (`undoing`) and the window waits for it.
            property real sentOutbox: -1
            property bool undoing: false
            // Its toast fades out before the window hides.
            property bool leaving: false
            closing: flow.quitting
            onCloseRequested: flow.closeWindow(w)
            pills.flow: flow
            DraftWriter { id: writer; host: w }
            ComposerPopups { id: windowPopups; slot: w }
            Connections {
                target: w.toast
                function onActionClicked() { flow.toastActed(w) }
                function onDismissed() { flow.toastDismissedIn(w) }
                function onAboutToHide() {
                    w.toastClosing = true
                    flow.toastLeaves(w)
                }
                function onClosed() { flow.toastClosedIn(w) }
            }
            // Z undoes the send while the window shows its toast: the form has no focus then.
            KeyAction {
                action: "app.undo"
                enabled: w.sentOutbox >= 0 && w.undoAction !== null && w.toast.visible
                onActivated: w.undoAction("z")
            }

            form.status: w.state && !sender ? qsTr("Choose a From account to save and send.") : writer.failed ? writer.statusText : flow.fileStatus(w.state) || writer.statusText
            form.statusError: writer.failed
            form.onSubjectChanged: writer.edit()
            form.attachments: flow.filesOf(w.state)
            form.canAttach: !!sender
            form.pasteAttachment: () => flow.pasteFiles(w.state)
            form.cleanHtml: html => Composer.cleanHtml(html)
            form.spelling: Spelling
            form.formatBarShown: settings.sheetFormatBar
            form.onFormatBarShownChanged: settings.sheetFormatBar = w.form.formatBarShown
            form.onAttachClicked: flow.chooseFiles(w.state)
            form.canMore: true
            form.onMoreClicked: anchor => flow.openBookingMenu(anchor, w.form)
            form.canUseEditor: textEditor.on
            form.onEditorRequested: textEditor.requestIn(w)
            form.bodyLocked: textEditor.locked(w.state)
            form.sendReason: flow.sendReason(w.state)
            form.notice: textEditor.notice(w.state)
            form.noticeTone: textEditor.noticeTone(w.state)
            form.noticeIcon: textEditor.noticeIcon(w.state)
            form.noticeAction: textEditor.noticeAction(w.state)
            form.onNoticeActionClicked: textEditor.act(w)
            form.onFilesDropped: urls => { if (w.state) flow.addFiles(w.state.draftId, urls, "drag") }
            form.onImagesDropped: (urls, position) => flow.addImages(w, urls, position)
            form.quoteFolded: flow.canUnfold(w.state)
            form.quoteLabel: w.state?.kind === "forward" ? qsTr("Show forwarded message") : qsTr("Show quoted text")
            form.onQuoteOpened: flow.openQuote(w)
            form.signatureBlock: flow.blockOf(w.state) ? windowBlock : null
            form.signatureBelow: flow.blockOf(w.state)?.below ?? false
            Component {
                id: windowBlock
                ComposeSignature {
                    stored: JSON.stringify(flow.blockOf(w.state)?.stored ?? null)
                    onEditClicked: flow.editSignature(w)
                    onRemoveClicked: flow.removeSignature(w)
                }
            }
            form.onAttachmentOpened: i => flow.previewFile(w.state, w.form, i)
            form.onAttachmentOpenExternal: i => windowPopups.fileViewer.openFile(flow.filesOf(w.state)[i])
            form.onAttachmentRemoved: i => flow.removeFile(w.state, i)
            form.canSend: !!sender && !flow.fileStatus(w.state) && flow.hasRecipient(w.state, w.form.recipientEditor)
            form.canSendAndArchive: flow.canSendAndArchive(w.state)
            form.modes: flow.modesOf(w.state)
            form.mode: w.state?.kind ?? ""
            form.onModeChosen: mode => flow.switchMode(w, mode)
            form.snippets: flow.snippetRows
            form.onSnippetChosen: (index, from, to) => flow.insertSnippet(w, index, from, to)
            form.accounts: flow.senders
            form.fromAddress: flow.senderOf(w.state)?.address ?? ""
            form.recipients: w.state ? w.state.recipients : []
            form.inert: w.state !== null && flow.sends.submitting(w.state.key)
            form.sendButton.submitting: w.form.inert
            form.enabled: w.sentOutbox < 0
            form.suggestions: flow.suggest(w.form.recipientEditor.activeText, w.state)
            form.onSuggestionAccepted: (index, field) => flow.acceptPerson(w, w.form.suggestions[index], field)
            form.onRecipientEntered: (text, field) => flow.editRecipients(w, JSON.parse(Composer.recipients(text)), field)
            form.onRecipientRemoved: index => flow.editRecipients(w, [], "", index)
            form.onFromChanged: address => flow.chooseFrom(w, address)
            form.onSendClicked: flow.send(flow.fieldsOf(w), { via: "compose_window" })
            form.onSendLaterChosen: when => flow.send(flow.fieldsOf(w), { at: when, via: "compose_window" })
            form.sendButton.canCancelOnReply: flow.isReply(w.state?.kind)
            form.recipientEditor.externalEmails: flow.externalOf(w.state)
            form.onSendAndArchiveClicked: flow.send(flow.fieldsOf(w), { archive: true, via: "compose_window" })
            form.onDiscardClicked: {
                const state = flow.fieldsOf(w)
                flow.releaseWindow(w)
                flow.discard(state)
            }
        }
    }

    // Quitting with mail in the Outbox. Online: Cancel (focus), Quit anyway, Send now and quit
    // (primary, "Sending…" until the Outbox is empty). Offline: Cancel, Quit anyway. A plain
    // Enter never sends or quits. Drafts are already saved when this dialog opens.
    Dialog {
        id: quitDialog

        readonly property var info: JSON.parse(coreObject.quitDialogState(flow.waiting, flow.failedCount, flow.offline))
        readonly property bool canSendNow: info.canSendNow
        readonly property int messages: info.messages

        title: messages === 1 ? qsTr("1 message is waiting to be sent")
            : messages > 1 ? qsTr("%1 messages are waiting to be sent").arg(messages)
            : ""
        body: [
            flow.waiting === 0 ? ""
                : flow.offline
                ? (flow.waiting === 1 ? qsTr("You are offline. It is sent the next time you open Mailbox while online.")
                                      : qsTr("You are offline. They are sent the next time you open Mailbox while online."))
                : (flow.waiting === 1 ? qsTr("If you quit now, it is sent the next time you open Mailbox.")
                                      : qsTr("If you quit now, they are sent the next time you open Mailbox.")),
            flow.failedCount === 0 ? ""
                : flow.failedCount === 1 ? qsTr("1 message needs attention in the Outbox.")
                : qsTr("%1 messages need attention in the Outbox.").arg(flow.failedCount),
        ].filter(line => line !== "").join(" ")
        confirmText: canSendNow ? qsTr("Send now and quit") : qsTr("Quit anyway")
        alternativeText: !canSendNow ? "" : qsTr("Quit anyway")
        enterConfirms: false
        closeOnConfirm: false
        busy: flow.sendingNow || flow.quitWhenSent
        busyText: qsTr("Sending…")
        onAccepted: {
            const plan = JSON.parse(coreObject.quitSendNowPlan(canSendNow, JSON.stringify(flow.outbox)))
            if (plan.action === "quit") {
                flow.quit()
                return
            }
            flow.sends.releaseQuitHolds()
            flow.failuresWhenQuitting = plan.failures
            flow.sendingNow = true
            Composer.sendNow()
        }
        onAlternativeChosen: flow.quit()
        onRejected: {
            // The countdowns go on from the second they stopped at.
            const resumed = flow.sends.releaseQuitHolds()
            flow.stopQuit()
            for (const r of resumed) flow.showPill(r)
        }
        onClosed: {
            flow.sends.releaseQuitHolds()
            if (flow.quitAfterDialog) {
                flow.quitAfterDialog = false
                flow.quitRequested()
            }
        }
    }
}
