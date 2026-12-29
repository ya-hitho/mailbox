import QtQuick
import Mailbox
import Mailbox.Ui

// The sends of this run, one record each (docs/adr/0028). The state and rules live in
// `mailbox_app_core::send_tracker`; this item keeps the QML interface, Qt timers, clock reads,
// signals and object identity. ComposeFlow makes a record at Send, Send later too, and hands it
// the engine's answers. The tracker never calls the engine: it asks the flow (`undoWanted`,
// `holdWanted`), which acts only for a person's action.
Item {
    id: tracker

    property SendTrackerCore core: SendTrackerCore { id: coreObject }

    // The Outbox rows that are not scheduled (Composer.outboxJson), how this run's Messages left
    // the Outbox (Composer.outboxDoneJson), the Accounts' states (MailService.accountStatesJson)
    // and the Accounts (MailService.accountsJson).
    property var rows: []
    property var done: []
    property var accountStates: []
    property var accounts: []
    // The Outbox Message whose pill the pointer or the focus holds, -1 for none.
    property real hoverOutbox: -1
    // The quit question shows: every countdown waits for the person's answer.
    property bool quitHold: false

    // One record per send. The field shape lives in `Record` (`crates/app-core/src/send_tracker.rs`).
    property var records: []
    property int revision: 0
    // Undo requests of Outbox Messages that no record has (an earlier run's), by Outbox id.
    property var asked: ({})

    // By thread: the send status its list row shows, { status: countdown | sending | queued |
    // notSent, seconds } (seconds only for a countdown that runs).
    property var rowStatus: ({})
    // By thread: the person's own messages on their way, as the reader's stack items.
    property var outgoing: ({})

    // A card retires off screen this long after its message left, if its copy never came.
    property int retireAfter: 24 * 3600 * 1000
    // Offline, each try of the backoff shows Sending for a moment: a Sending shorter than this is
    // such a probe, not a send on its way, and it is no new try.
    readonly property int offlineProbe: 400

    // What the core reports changed, exposed as the same public names.
    property real _heldOutbox: -1
    property var _undoable: null
    property int _unackedWaiting: 0
    property int _quietCount: 0
    property bool _hourlyRunning: false
    readonly property real heldOutbox: _heldOutbox
    readonly property var undoable: _undoable
    readonly property int unackedWaiting: _unackedWaiting
    readonly property int quietCount: _quietCount

    // The flow takes the send back (Composer.undo), or holds or resumes its undo window
    // (Composer.setUndoHeld).
    signal undoWanted(real outbox)
    signal holdWanted(real outbox, bool held)
    // A record went: it left, was taken back elsewhere or was refused. `record` is its last state.
    signal released(var record)

    // The thread in the main window's reader (AppShell.currentThread), its messages
    // (view::MessageView), and the reader of its previews (ThreadReader).
    property real thread: -1
    property var messages: []
    property var reader: null
    onThreadChanged: {
        if (coreObject) updateMainView(false)
        if (records.length) schedule()
    }
    onMessagesChanged: {
        if (!coreObject) return
        updateMainView(true)
        _applyEnvelope(JSON.parse(coreObject.messagesFollow(Date.now(), _formatNow())))
    }
    onReaderChanged: if (coreObject) updateMainView(false)

    // `messages` with the copies and mirrors that the sends cover left out, as the reader shows
    // them. It changes with `messages` at once, and with the covered ids.
    property var shownMessages: []
    property var shownFrom: null
    // The messages that the sends cover, as their sorted ids ("3,17").
    property string coveredIds: ""
    // The previews asked of the reader, by Outbox id.
    property var previewsAsked: ({})

    // The same for a thread in a window of its own (ReaderWindow), which adds it while it is open.
    component View: Item {
        property real thread: -1
        property var messages: []
        property var reader: null
        property var shownMessages: []
        property var shownFrom: null
        property string coveredIds: ""
        property var previewsAsked: ({})
        property var tracker: null
        property string trackerId: ""
        onMessagesChanged: if (tracker) tracker.viewMessagesChanged(this)
        onThreadChanged: if (tracker) tracker.viewMetaChanged(this)
        onReaderChanged: if (tracker) tracker.viewMetaChanged(this)
    }
    // Every thread on screen: the tracker itself stands for the main reader's.
    property var views: [tracker]

    // The list's entries of replies on their way (ThreadListModel.setSending), by Outbox id.
    property string listSending: "[]"
    property var listKept: ({})
    property var listParts: ({})
    property var listAsked: ({})
    property var listDone: ({})
    readonly property int listLife: 24 * 60 * 60 * 1000
    readonly property int listWait: 400
    // The reader is to parse what left (ThreadReader.previewOutbox).
    signal listPreviewWanted(real outbox)
    // A send's copy is known: compositions that answer its pending id take the copy's id.
    signal copyFound(real pendingId, real copyId)

    // The copies told, by Outbox id.
    property var copiesTold: ({})

    // The bridge's object ids and record inputs that JSON cannot carry: QML objects and dates.
    property bool _started: false
    property int _nextViewId: 1
    property var _viewIds: []
    property var _viewObjects: []
    property var _slots: []
    property var _statesByKey: ({})
    property var _rawByKey: ({})
    property real _edgeGen: -1
    property real _tickGen: -1
    property real _listGen: -1

    Connections {
        target: tracker.reader
        function onOutboxPreviewed(outbox, json) { tracker.previewed(outbox, json) }
    }
    // A card that stays after its message left: each hour, look whether it may go.
    Timer {
        interval: 3600 * 1000
        repeat: true
        running: tracker._hourlyRunning
        onTriggered: tracker.sync()
    }
    Timer { id: syncSoon; interval: 0; onTriggered: tracker.sync() }
    Timer { id: edges; onTriggered: tracker.sync() }
    Timer {
        id: ticks
        onTriggered: {
            tracker.publish()
            tracker.plan()
        }
    }
    Timer { id: listTimer; onTriggered: tracker.listSync() }

    Component.onCompleted: {
        _started = true
        if (!coreObject) return
        _applyEnvelope(JSON.parse(coreObject.setRows(JSON.stringify(rows ?? []))))
        _applyEnvelope(JSON.parse(coreObject.setAccountStates(JSON.stringify(accountStates ?? []))))
        _applyEnvelope(JSON.parse(coreObject.setAccounts(JSON.stringify(accounts ?? []))))
        coreObject.setRetireAfter(retireAfter)
        if (hoverOutbox !== -1) coreObject.setHoverOutbox(hoverOutbox)
        updateMainView(true)
        _applyEnvelope(JSON.parse(coreObject.messagesFollow(Date.now(), _formatNow())))
        _applyEnvelope(JSON.parse(coreObject.setDone(JSON.stringify(done ?? []), Date.now(), _formatNow())))
    }
    onRowsChanged: {
        if (!coreObject) return
        _applyEnvelope(JSON.parse(coreObject.setRows(JSON.stringify(rows ?? []))))
        if (records.length) schedule()
    }
    onDoneChanged: {
        if (!coreObject) return
        _applyEnvelope(JSON.parse(coreObject.setDone(JSON.stringify(done ?? []), Date.now(), _formatNow())))
        if (records.length) schedule()
    }
    onAccountStatesChanged: {
        if (!coreObject) return
        _applyEnvelope(JSON.parse(coreObject.setAccountStates(JSON.stringify(accountStates ?? []))))
        if (records.length) schedule()
    }
    onAccountsChanged: {
        if (!coreObject) return
        _applyEnvelope(JSON.parse(coreObject.setAccounts(JSON.stringify(accounts ?? []))))
        if (records.length) schedule()
    }
    onHoverOutboxChanged: {
        if (!coreObject) return
        _applyEnvelope(JSON.parse(coreObject.setHoverOutbox(hoverOutbox)))
        if (records.length) schedule()
    }
    onRetireAfterChanged: if (coreObject) coreObject.setRetireAfter(retireAfter)

    // ---- Core plumbing ----

    function _formatNow() {
        const value = Format.now
        return (value === undefined || value === null) ? -1 : value
    }
    function _json(value) { return JSON.stringify(value ?? null) }
    function _arrayJson(value) { return JSON.stringify(value ?? []) }

    function _slotToken(slot) {
        if (slot === null || slot === undefined) return "null"
        for (let i = 0; i < _slots.length; ++i)
            if (_slots[i] === slot) return String(i)
        _slots.push(slot)
        return String(_slots.length - 1)
    }
    function _slotFromToken(token) {
        if (token === null || token === undefined || token === "" || token === "null") return null
        const at = Number(token)
        return at >= 0 && at < _slots.length ? _slots[at] : null
    }
    function _materializeRecord(raw, keepRaw = true) {
        if (!raw) return null
        const record = Object.assign({}, raw)
        const key = String(record.key)
        if (_statesByKey[key] !== undefined) record.state = _statesByKey[key]
        if (record.options) {
            record.options = Object.assign({}, record.options, {
                at: record.options.at === null || record.options.at === undefined ? null : new Date(record.options.at)
            })
        }
        record.slot = _slotFromToken(record.slot)
        if (keepRaw) _rawByKey[key] = JSON.stringify(raw)
        return record
    }
    function _recordFrom(raw, keepRaw = true) {
        const materialized = _materializeRecord(raw, keepRaw)
        if (!materialized) return null
        const existing = tracker.records.find(entry => entry.key === materialized.key)
        return existing ?? materialized
    }
    function _raw(record) {
        if (record === null || record === undefined) return "null"
        if (record.key !== undefined && _rawByKey[String(record.key)] !== undefined)
            return _rawByKey[String(record.key)]
        return JSON.stringify(record)
    }
    function _viewById(id) {
        const at = _viewIds.indexOf(id)
        return at >= 0 ? _viewObjects[at] : null
    }

    function _applyTimers(t) {
        if (!t) return
        if (t.edgeGeneration !== _edgeGen) {
            _edgeGen = t.edgeGeneration
            if (t.edgeMs === null || t.edgeMs === undefined) edges.stop()
            else { edges.interval = t.edgeMs; edges.restart() }
        }
        if (t.tickGeneration !== _tickGen) {
            _tickGen = t.tickGeneration
            if (t.tickMs === null || t.tickMs === undefined) ticks.stop()
            else { ticks.interval = t.tickMs; ticks.restart() }
        }
        if (t.listGeneration !== _listGen) {
            _listGen = t.listGeneration
            if (t.listMs === null || t.listMs === undefined) listTimer.stop()
            else { listTimer.interval = t.listMs; listTimer.restart() }
        }
    }

    function _applyOutputs(o) {
        if ("records" in o) {
            const raw = o.records ?? []
            tracker.records = raw.map(entry => _materializeRecord(entry))
        }
        if ("revision" in o) tracker.revision = o.revision
        if ("asked" in o) tracker.asked = o.asked
        if ("rowStatus" in o) tracker.rowStatus = o.rowStatus
        if ("outgoing" in o) tracker.outgoing = o.outgoing
        if ("heldOutbox" in o) _heldOutbox = o.heldOutbox
        if ("undoable" in o) {
            if (!o.undoable) _undoable = null
            else {
                const existing = tracker.records.find(entry => entry.key === o.undoable.key)
                _undoable = existing ?? _materializeRecord(o.undoable)
            }
        }
        if ("unackedWaiting" in o) _unackedWaiting = o.unackedWaiting
        if ("quietCount" in o) _quietCount = o.quietCount
        if ("copiesTold" in o) tracker.copiesTold = o.copiesTold
        if ("listSending" in o) tracker.listSending = o.listSending
        if ("listKept" in o) tracker.listKept = o.listKept
        if ("listParts" in o) tracker.listParts = o.listParts
        if ("listAsked" in o) tracker.listAsked = o.listAsked
        if ("listDone" in o) tracker.listDone = o.listDone
        if ("quitHold" in o) tracker.quitHold = o.quitHold
        if ("hourlyRunning" in o) _hourlyRunning = o.hourlyRunning
        if ("timers" in o) _applyTimers(o.timers)
    }

    function _applyShown(update) {
        const view = update.id === "0" ? tracker : _viewById(update.id)
        if (!view) return
        const covered = update.coveredIds === ""
            ? [] : update.coveredIds.split(",").map(Number)
        const set = new Set(covered)
        view.shownFrom = view.messages
        view.shownMessages = (view.messages ?? []).filter(message => !set.has(message.id))
        if (view.coveredIds !== update.coveredIds) view.coveredIds = update.coveredIds
    }

    function _applyPreviews(update) {
        const view = update.id === "0" ? tracker : _viewById(update.id)
        if (!view) return
        const reader = view.reader
        if (reader) {
            for (const outbox of update.asked ?? []) reader.previewOutbox(outbox)
            for (const outbox of update.forgotten ?? []) reader.forgetPreview(outbox)
        }
        view.previewsAsked = update.previewsAsked ?? {}
    }

    function _applyEnvelope(env) {
        _applyOutputs(env.outputs ?? {})
        const effects = env.effects ?? {}
        for (const pair of effects.hold ?? []) holdWanted(pair[0], pair[1])
        for (const outbox of effects.listPreviewWanted ?? []) listPreviewWanted(outbox)
        for (const outbox of effects.undo ?? []) undoWanted(outbox)
        for (const raw of effects.released ?? []) released(_materializeRecord(raw))
        for (const update of effects.shown ?? []) _applyShown(update)
        for (const pair of effects.copyFound ?? []) copyFound(pair[0], pair[1])
        for (const update of effects.previews ?? []) _applyPreviews(update)
        if (effects.schedule === true) schedule()
    }

    function schedule() { syncSoon.restart() }

    function updateMainView(messagesChanged) {
        coreObject.updateView("0", tracker.thread, _arrayJson(tracker.messages), !!tracker.reader, true, messagesChanged)
    }
    function viewMessagesChanged(view) {
        if (!view || !view.trackerId || !coreObject) return
        coreObject.updateView(view.trackerId, view.thread, _arrayJson(view.messages), !!view.reader, false, true)
        _applyEnvelope(JSON.parse(coreObject.messagesFollow(Date.now(), _formatNow())))
    }
    function viewMetaChanged(view) {
        if (!view || !view.trackerId || !coreObject) return
        coreObject.updateView(view.trackerId, view.thread, _arrayJson(view.messages), !!view.reader, false, false)
    }

    // Every thread on screen: the tracker itself stands for the main reader's.
    function addView(view) {
        if (!view || !coreObject) return
        const id = String(_nextViewId++)
        view.trackerId = id
        view.tracker = tracker
        _viewIds.push(id)
        _viewObjects.push(view)
        tracker.views = [tracker].concat(_viewObjects)
        _applyEnvelope(JSON.parse(coreObject.addView(
            id, view.thread, _arrayJson(view.messages), !!view.reader, Date.now(), _formatNow())))
    }
    function removeView(view) {
        if (!view) return
        const id = view.trackerId
        view.tracker = null
        view.trackerId = ""
        _viewObjects = _viewObjects.filter(entry => entry !== view)
        _viewIds = _viewIds.filter(entry => entry !== id)
        tracker.views = [tracker].concat(_viewObjects)
        if (coreObject) _applyEnvelope(JSON.parse(coreObject.removeView(id, Date.now(), _formatNow())))
    }
    // The readers' messages follow at once, sends or none: a copy that syncs never shows beside
    // its card, not even for one turn.
    function messagesFollow() {
        if (!coreObject) return
        updateMainView(false)
        for (let i = 0; i < _viewObjects.length; ++i) {
            const view = _viewObjects[i]
            coreObject.updateView(view.trackerId, view.thread, _arrayJson(view.messages), !!view.reader, false, false)
        }
        _applyEnvelope(JSON.parse(coreObject.messagesFollow(Date.now(), _formatNow())))
    }
    // Message `id` as a reader shows it, or null.
    function messageIn(id) {
        for (const view of views) {
            const message = (view.messages ?? []).find(entry => entry.id === id)
            if (message) return message
        }
        return null
    }

    // ---- Rules and record lookup ----

    function viaFor(how) { return coreObject.viaFor(how ?? "") }
    function isReply(kind) { return coreObject.isReply(kind ?? "") }
    function ep(r, row, outcome, account, at) {
        const currentAccounts = accounts
        const currentStates = accountStates
        const currentRows = rows
        if (!currentAccounts || !currentStates || !currentRows) return ""
        return coreObject.ep(_raw(r), _json(row), _json(outcome), _json(account), at ?? Date.now())
    }
    function target(r) { return coreObject.target(_raw(r)) }
    function heldOf(row) { return coreObject.heldOf(_json(row)) }
    function leftMs(r) { return coreObject.leftMs(_raw(r), Date.now()) }
    function secondsLeft(r) { return coreObject.secondsLeft(_raw(r), Date.now()) }

    function recordFor(key) {
        const current = records
        if (!current) return null
        return _recordFrom(JSON.parse(coreObject.recordFor(key)))
    }
    function recordOf(outbox) {
        const current = records
        if (!current) return null
        return _recordFrom(JSON.parse(coreObject.recordOf(outbox)))
    }
    function tracks(outbox) {
        const current = records
        return !!current && coreObject.tracks(outbox)
    }
    function submitting(key) {
        const current = records
        const rev = revision
        return !!current && rev >= 0 && coreObject.submitting(key)
    }
    function pillFor(slot) {
        const current = records
        const rev = revision
        if (!current || rev < 0) return null
        return _recordFrom(JSON.parse(coreObject.pillFor(_slotToken(slot))))
    }
    function outgoingFor(thread) { return outgoing[thread] ?? [] }

    // The preview of `outbox` came (ThreadReader.outboxPreviewed): { outbox, pendingId,
    // messageId, thread, view }, or { outbox, error }.
    function previewed(outbox, json) {
        _applyEnvelope(JSON.parse(coreObject.previewed(outbox, json, Date.now(), _formatNow())))
    }
    // Each reply asks for its preview at the ack, so its card and page are there at the launch; the
    // preview goes with its send. The main reader asks for all, and its answer is the record's; a
    // window's reader asks for its own thread's, for the page of the card it shows.
    function askPreviews() {
        if (coreObject) _applyEnvelope(JSON.parse(coreObject.askPreviews()))
    }
    function hasCard(r) { return coreObject.hasCard(_raw(r)) }
    function cardless(r) {
        const mainReader = reader
        return mainReader === reader && coreObject.cardless(_raw(r))
    }
    function statusOf(r) { return coreObject.statusOf(_raw(r)) }
    function edgeOf(r) { return coreObject.edgeOf(_raw(r)) }
    function bannerOf(r) {
        const currentAccounts = accounts
        const currentStates = accountStates
        const currentRows = rows
        if (!currentAccounts || !currentStates || !currentRows) return null
        return JSON.parse(coreObject.bannerOf(_raw(r)))
    }
    function copyOf(r) { return coreObject.copyOf(_raw(r)) }
    function resolve(id) {
        const current = records
        return current ? coreObject.resolve(id) : id
    }
    function replyTarget(thread) {
        const currentOutgoing = outgoing
        return currentOutgoing ? coreObject.replyTarget(thread) : -1
    }
    function holdsReplyBar(thread) {
        const current = records
        return !!current && coreObject.holdsReplyBar(thread)
    }
    function retired(r) {
        const allViews = views
        return !!allViews && coreObject.retired(_raw(r), Date.now())
    }
    function publishCover() {
        if (coreObject) _applyEnvelope(JSON.parse(coreObject.publishCover(Date.now(), _formatNow())))
    }
    function accountFor(id) {
        const currentAccounts = accounts
        const currentStates = accountStates
        if (!currentAccounts || !currentStates) return null
        return JSON.parse(coreObject.accountFor(id))
    }

    // ---- Record lifecycle ----

    // `state` leaves its composer for the Outbox: in `undoMs` ms (0: at once), or at `options.at`
    // (Send later).
    function begin(state, options, origin, slot, undoMs) {
        if (state && state.key !== undefined) _statesByKey[String(state.key)] = state
        const opts = options ?? {}
        const at = opts.at === undefined || opts.at === null
            ? null : (typeof opts.at === "number" ? opts.at : opts.at.getTime())
        const optionsJson = JSON.stringify({ archive: !!opts.archive, at: at })
        const env = JSON.parse(coreObject.begin(
            JSON.stringify(state ?? {}), optionsJson, origin ?? "", _slotToken(slot),
            undoMs ?? 0, Date.now(), _formatNow()))
        _applyEnvelope(env)
        return _recordFrom(env.result)
    }
    // The ack: the send is Outbox Message `outbox`, which leaves at `sendAtMs`. An Undo asked
    // before the ack goes now. Null for a key this run did not send, or a second ack.
    function acked(key, outbox, sendAtMs) {
        const env = JSON.parse(coreObject.acked(key, outbox, sendAtMs, Date.now(), _formatNow()))
        _applyEnvelope(env)
        return _recordFrom(env.result)
    }
    // The send never reached the Outbox: its record goes. Null for an unknown key.
    function refused(key, text) {
        const env = JSON.parse(coreObject.refused(key, text, Date.now(), _formatNow()))
        _applyEnvelope(env)
        return _recordFrom(env.result)
    }
    // Takes Outbox Message `outbox` back for `via`. False when it is on its way back already.
    function undo(outbox, via) {
        const env = JSON.parse(coreObject.undo(outbox, via, Date.now(), _formatNow()))
        _applyEnvelope(env)
        return env.result === true
    }
    // Takes back the send with `key` that has no Outbox id yet: at its ack.
    function undoSubmitting(key, via) {
        const env = JSON.parse(coreObject.undoSubmitting(key, via, Date.now(), _formatNow()))
        _applyEnvelope(env)
        return env.result === true
    }
    // Outbox Message `outbox` is a draft again (`draft`: its JSON): { record, via }.
    function undone(outbox, draft) {
        const env = JSON.parse(coreObject.undone(outbox, draft, Date.now(), _formatNow()))
        _applyEnvelope(env)
        const result = env.result ?? { record: null, via: "" }
        return { record: _recordFrom(result.record), via: result.via ?? "" }
    }
    // Taking back, retrying or rescheduling `outbox` failed: an undo that was on its way is over.
    // The record as it was, or null.
    function undoFailed(outbox) {
        const env = JSON.parse(coreObject.undoFailed(outbox, Date.now(), _formatNow()))
        _applyEnvelope(env)
        return _materializeRecord(env.result, false)
    }
    // `outbox` left Mailbox. False for an Outbox Message no record has.
    function delivered(outbox) {
        const env = JSON.parse(coreObject.delivered(outbox, Date.now(), _formatNow()))
        _applyEnvelope(env)
        return env.result === true
    }
    function detach(key) {
        _applyEnvelope(JSON.parse(coreObject.detach(key, Date.now(), _formatNow())))
    }
    function markShown(key, shown) {
        _applyEnvelope(JSON.parse(coreObject.markShown(key, shown, Date.now(), _formatNow())))
    }
    function markArchived(key) {
        _applyEnvelope(JSON.parse(coreObject.markArchived(key, Date.now(), _formatNow())))
    }
    // How the window shows the send after its countdown: "card" (its own card in the reader) or
    // "pill".
    function markPresented(key, presented) {
        _applyEnvelope(JSON.parse(coreObject.markPresented(key, presented, Date.now(), _formatNow())))
    }
    // The send's pill, its Undo and its failures show in `slot` from now on.
    function moveSlot(key, slot) {
        const env = JSON.parse(coreObject.moveSlot(key, _slotToken(slot), Date.now(), _formatNow()))
        _applyEnvelope(env)
        return _recordFrom(env.result)
    }
    // The composition is back in its composer, or the flow is done with the send.
    function release(key) {
        _applyEnvelope(JSON.parse(coreObject.release(key, Date.now(), _formatNow())))
    }
    // The quit question holds every countdown, also one that starts while it shows.
    function holdForQuit() {
        _applyEnvelope(JSON.parse(coreObject.holdForQuit(Date.now(), _formatNow())))
    }
    // The quit question closed: the countdowns it held go on. The releases go out now, before
    // the quit's own wait for the engine. Returns the sends that count down again.
    function releaseQuitHolds() {
        const env = JSON.parse(coreObject.releaseQuitHolds(Date.now(), _formatNow()))
        _applyEnvelope(env)
        return (env.result ?? []).map(raw => _recordFrom(raw))
    }
    function heldOutboxes() {
        const current = records
        return current ? JSON.parse(coreObject.heldOutboxes()) : []
    }

    // ---- Sync and the thread list ----

    function sync() {
        if (!coreObject) return
        _applyEnvelope(JSON.parse(coreObject.sync(Date.now(), _formatNow())))
    }
    function publish() {
        if (!coreObject) return
        _applyEnvelope(JSON.parse(coreObject.publish(Date.now(), _formatNow())))
    }
    function plan() {
        if (!coreObject) return
        _applyEnvelope(JSON.parse(coreObject.plan(Date.now())))
    }
    function listSync() {
        if (!coreObject) return
        _applyEnvelope(JSON.parse(coreObject.listSync(Date.now(), _formatNow())))
    }
    // The reader parsed what left: the list shows its preview.
    function listPreviewed(outbox, json) {
        if (!coreObject) return
        _applyEnvelope(JSON.parse(coreObject.listPreviewed(outbox, json, Date.now(), _formatNow())))
    }
    // The store lists `thread` as the send `messageId` shows it: its entry is no longer needed.
    function listConverged(thread, messageId) {
        if (!coreObject) return
        _applyEnvelope(JSON.parse(coreObject.listConverged(thread, messageId ?? "", Date.now(), _formatNow())))
    }
}
