import QtQuick
import QtQuick.Templates as T
import Mailbox
import Mailbox.Ui

// The motion director of the sends (docs/adr/0028). For each send it plays one step at a time,
// from what the window shows of it (`shown`) to what its engine phase asks for
// (`tracker.target`). It decides no state and never calls the engine: a step that cannot play, or
// that finish() ends, leaves its end state, and the next sync() goes on from there.
// Its own steps: the fold of the reply box or the sheet into the pill (into "Sending" with Undo
// send off), the countdown, the Undo press and the unfold back into the composer. It picks the
// path of each send (its card in the reader, or its pill) and calls `cards` and `pills` for their
// steps, in the order the reader and the list need: the page holds its place before each change
// of its height, and the tracker hears what showed only after the signal that brought the change.
// It lies over the window's overlay, above the toasts, and takes no input. A step reads its
// geometry and takes its snapshot in one frame, and moves (its "go") once the snapshot holds that
// frame: no frame shows a composer gone before its snapshot, and none shows it twice.
Item {
    id: stage

    // The stage's play state and decision rules live in Mailbox's SendStageCore
    // (`crates/app-core/src/send_stage.rs`). This item keeps the QML tree, geometry mapping,
    // animations, stills, shell and scrim, timers, QML object identity and localized text.
    SendStageCore { id: coreObject }

    // ComposeFlow and its SendTracker; the ReaderPane and its MessageStack; the ListPane and its
    // ThreadListModel; the ThreadReader; the app's SendToast.
    property Item flow: null
    property Item tracker: null
    property Item pane: null
    property Item stack: null
    property Item list: null
    property QtObject inbox: null
    property QtObject reader: null
    property T.Popup toast: null
    // The thread on screen, and whether the reader shows (the compact reader page).
    property real thread: -1
    property bool readerShows: false
    // The parts that play the outgoing card's steps and the pill's own. Each lies over its window's
    // overlay by itself; a compose window's pill has its own part (ComposeWindow.pills).
    property Item cards: SendCardMotion { pane: stage.pane }
    property Item pills: SendPillMotion { flow: stage.flow }
    // No step plays here or in a part, and none waits to start: a capture waits for it.
    readonly property bool idle: running === 0 && !due && !wake.running && !cards.busy && !pills.busy

    // What the stage did of each send, by key: { step, shown, ackAt, undoAt, ... }.
    // Its `shown` runs ahead of the record's until the tracker takes it.
    property var plays: ({})
    // The steps that play now, here and in the parts.
    property int running: 0
    // The steps that keep the reader's updates waiting: a fold, an unfold, a card's holds.
    property int readerHolds: 0
    // The list keeps its updates while its rows slide.
    property bool inboxHeld: false
    // The fold or the unfold that the shell carries now: { key, go, land, ... }.
    property var carried: null
    // A card's page waits this long at most; then the card comes with a fade.
    readonly property int pageWait: 400

    parent: T.Overlay.overlay
    anchors.fill: parent
    z: 1
    enabled: false
    // It shows only while it carries a fold or an unfold: a visible child of the overlay under the
    // pointer keeps the swipes and Ctrl+wheel from the items under it, as an open popup does.
    visible: carried !== null

    // QML object references the core state omits (QML owns item identity).
    property var _slots: []
    property var _cards: ({})
    property var _hosts: ({})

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
    function _record(r) {
        if (r === null || r === undefined) return null
        return {
            key: Number(r.key),
            mode: r.mode ?? "",
            origin: r.origin ?? "",
            slot: _slotToken(r.slot),
            kind: r.kind ?? "",
            thread: Number(r.thread ?? -1),
            reply: Number(r.reply ?? -1),
            previewThread: Number(r.preview?.thread ?? -1),
            archive: !!r.options?.archive,
            outbox: Number(r.outbox ?? -1),
            undoing: r.undoing ?? "",
            shown: r.shown ?? "",
            presented: r.presented ?? "",
            archived: r.archived === true,
            draftId: r.draftId ?? "",
            target: tracker ? String(tracker.target(r)) : "gone"
        }
    }
    function _ctx(r) {
        const slot = r?.slot ?? null
        const parts = slot === flow ? pills : slot?.pills ?? null
        const card = r ? cardOf(r) : null
        const next = tracker && flow ? tracker.pillFor(flow) : null
        return {
            thread: thread,
            readerShows: readerShows,
            windowVisible: !!Window.window?.visible,
            windowActive: !!Window.window?.active,
            motion: motion(),
            motionScaleZero: Theme.motionScale === 0,
            canShowFailures: !!flow?.canShowFailures,
            flowSlot: _slotToken(flow),
            slotVisible: !!slot?.visible,
            toastVisible: !!slot?.toast?.visible,
            toastOutboxEq: !!slot && r !== null && slot.toastOutbox === r?.outbox,
            toastClosing: !!flow?.toastClosing,
            hasParts: !!parts,
            pillShows: r ? pillShows(r) : false,
            stageToastVisible: !!toast?.visible,
            flowToastOutboxEq: !!flow && r !== null && flow.toastOutbox === r?.outbox,
            cardPresent: !!card,
            cardPageReady: !!card?.pageReady,
            cardInView: !!card && inView(card),
            cardOnScreen: !!card && onScreen(card),
            carriedPresent: carried !== null,
            hostPresent: r ? !!_hosts[String(r.key)] : false,
            listPresent: !!list,
            inboxPresent: !!inbox,
            paneAtYEnd: !!pane?.flickable?.atYEnd,
            sheetVisible: !!flow?.sheet?.visible,
            hasStack: !!stack,
            hasNext: !!next,
            nextKey: next ? Number(next.key) : -1,
            nextIsSelf: !!next && r !== null && next.key === r?.key,
            nextTarget: next ? String(tracker.target(next)) : ""
        }
    }
    function applyStageState(state) {
        if (!state) return
        const raw = state.plays ?? {}
        const next = {}
        for (const k of Object.keys(raw)) {
            const entry = Object.assign({}, raw[k])
            entry.card = _cards[k] !== undefined ? _cards[k] : null
            entry.host = _hosts[k] !== undefined ? _hosts[k] : null
            next[k] = entry
        }
        for (const k of Object.keys(_cards)) if (!(k in raw)) delete _cards[k]
        for (const k of Object.keys(_hosts)) if (!(k in raw)) delete _hosts[k]
        plays = next
        running = state.running ?? 0
    }
    function _recOfKey(key) {
        const k = Number(key)
        return tracker ? tracker.recordFor(k) : null
    }

    // ---- QML effect ops returned by the core ----

    function _runOps(ops, r) {
        for (const op of ops ?? []) _runOp(op, r)
    }
    function _runOp(op, r) {
        if (op.op === "present") {
            if (op.needed) {
                const key = Number(op.key)
                const how = String(op.how ?? "")
                later(() => { if (tracker && tracker.recordFor(key)) tracker.markPresented(key, how) })
            }
        } else if (op.op === "mark") {
            const key = Number(op.key)
            const shown = String(op.shown ?? "")
            later(() => {
                if (tracker && tracker.recordFor(key)) tracker.markShown(key, shown)
                const state = JSON.parse(coreObject.clearShownIf(key, shown)).state
                applyStageState(state)
            })
        } else if (op.op === "flowLeave") {
            const rec = _recOfKey(op.key) ?? r
            if (rec && flow) flow.leave(rec)
        } else if (op.op === "flowShowPill") {
            const rec = _recOfKey(op.key) ?? r
            if (rec && flow) flow.showPill(rec, !!op.quiet)
        } else if (op.op === "archive") {
            const key = Number(op.key)
            const thread = Number(op.thread)
            later(() => { if (tracker && tracker.recordFor(key)) tracker.markArchived(key) })
            if (flow) flow.archiveRequested(thread)
        } else if (op.op === "pillsJump") {
            const rec = _recOfKey(op.key) ?? r
            if (rec) pills.jump(rec, toast, String(op.target ?? ""))
        } else if (op.op === "pillsLeaveMain") {
            const rec = _recOfKey(op.key) ?? r
            if (rec) pills.leave(rec, toast, false)
        } else if (op.op === "pillsJumpKey") {
            const next = _recOfKey(op.key)
            if (next) pills.jump(next, toast, String(op.target ?? ""))
        } else if (op.op === "handsOver") {
            const key = Number(op.key)
            later(() => { if (tracker && tracker.recordFor(key)) tracker.moveSlot(key, flow) })
        } else if (op.op === "pillCovered") {
            const slot = _slotFromToken(String(op.slot ?? ""))
            if (slot) slot.pillCovered = true
        } else if (op.op === "partsJump") {
            const rec = _recOfKey(op.key) ?? r
            const slot = _slotFromToken(String(op.slot ?? "")) ?? rec?.slot ?? null
            if (slot && rec) partsOf(rec)?.jump(rec, slot.toast, String(op.target ?? ""))
        } else if (op.op === "paneStay") {
            pane?.stay()
        } else if (op.op === "holdInbox") {
            if (list) list.rowMotion = true
            inboxHeld = true
            if (inbox) inbox.hold = true
            inboxHold.restart()
        } else if (op.op === "leaveAnswered") {
            const rec = _recOfKey(op.key) ?? r
            if (rec) leaveAnswered(rec)
        } else if (op.op === "newsPill") {
            const rec = _recOfKey(op.key) ?? r
            if (rec) pills.jump(rec, toast, String(op.target ?? ""))
        } else if (op.op === "revealCard") {
            const card = _cards[String(Number(op.key))]
            if (card !== undefined && card !== null) cards.reveal(card)
        } else if (op.op === "reverseVisual") {
            if (!op.needed) return
            const slot = _slotFromToken(String(op.slot ?? ""))
            if (slot?.toast) {
                slot.toast.track.fadeOut()
                slot.toast.glyph.flipBack(false)
            }
        } else if (op.op === "undoPressVisual") {
            if (!op.needed) return
            const slot = _slotFromToken(String(op.slot ?? ""))
            if (slot?.toast) slot.toast.pressUndo()
        }
    }
    function _finishRestore(d, r, host) {
        const h = host ?? null
        if (d.quietClose && r?.slot?.toast) r.slot.toast.quietClose()
        applyStageState(d.state)
        _runOps(d.ops, r)
        if (d.focusBack && h) focusBack(h)
        if (d.releaseLater && r) later(() => tracker.release(Number(r.key)))
    }

    // S0: Send was pressed for `record` (ComposeFlow.send, once its record began). Send plays its
    // press for a click and its composer for the keys; `pulse` plays it for a send that came
    // another way (the checks before a send). The fold starts as soon as the engine has the send.
    function press(record, pulse) {
        if (pulse) composer(record)?.sendButton.pulse()
    }

    // Starts the next step of each send that has none.
    function sync() {
        due = false
        // Each sync asks again for the waits it still has: a wait whose fact came keeps no wake.
        wake.stop()
        if (!tracker) return
        const records = tracker.records.map(r => _record(r))
        const d = JSON.parse(coreObject.sync(JSON.stringify(records)))
        applyStageState(d.state)
        for (const key of d.advance ?? []) {
            const r = tracker.recordFor(Number(key))
            if (r) advance(r)
        }
    }

    // A sync in the next turn: until it has run, a step may be about to start (`idle`).
    property bool due: false
    Timer { id: soonTimer; interval: 0; onTriggered: stage.sync() }
    function soon() {
        due = true
        soonTimer.restart()
    }

    // Every motion to its end state now, its holds released. The next sync() shows each send's
    // phase with no motion.
    function finish() {
        const hasCarried = carried !== null
        const d = JSON.parse(coreObject.finish(hasCarried, hasCarried ? Number(carried.key) : -1))
        applyStageState(d.state)
        if (d.endCarried) endCarried()
        for (const key of d.enteredKeys ?? []) entered(Number(key))
        cards.finish()
        pills.finish()
        pane?.stopGlide()
        while (readerHolds > 0) holdReader(false)
        letInbox()
        // The end states show with no motion: the stage is idle from here.
        soonTimer.restart()
    }

    // ---- What each send needs next ----

    function play(key) {
        const d = JSON.parse(coreObject.play(Number(key)))
        applyStageState(d.state)
        return plays[String(key)] ?? null
    }
    // What the window shows of `r`: what the stage set last, until the tracker has it.
    function shownOf(r) { return coreObject.shownOf(Number(r.key), String(r.shown ?? "")) }
    function advance(r) {
        const d = JSON.parse(coreObject.advance(JSON.stringify(_record(r)), JSON.stringify(_ctx(r)), Date.now()))
        applyStageState(d.state)
        if (d.needJump && jump(r, plays[String(r.key)] ?? null, d.target, d.shown)) return
        if (d.next === "submitted") submitted(r, plays[String(r.key)] ?? null, d.target)
        else if (d.next === "counting") counting(r, plays[String(r.key)] ?? null, d.target)
        else if (d.next === "afterLaunch") afterLaunch(r, plays[String(r.key)] ?? null, d.target, d.shown)
    }

    // The ack came for a send its composer still holds: it folds, or a window shows its pill.
    function submitted(r, p, target) {
        const d = JSON.parse(coreObject.submitted(JSON.stringify(_record(r)), String(target), JSON.stringify(_ctx(r)), Date.now()))
        applyStageState(d.state)
        _runOps(d.ops, r)
        if (d.kind === "wake") return wakeAt(d.at)
        if (d.kind === "windowPill") return windowPill(r, p, String(d.target ?? target))
        if (d.kind === "directRise") return directRise(r, p)
        if (d.kind === "fold") return fold(r, !!d.sending)
    }

    // The pill counts down.
    function counting(r, p, target) {
        const d = JSON.parse(coreObject.counting(JSON.stringify(_record(r)), String(target), JSON.stringify(_ctx(r)), Date.now()))
        applyStageState(d.state)
        _runOps(d.ops, r)
        if (d.kind === "unfold") return unfold(r, p)
        if (d.kind === "pillStep") return pillStep(r, p, d.name, d.target)
        if (d.kind === "launch") return launch(r, p, d.target)
    }

    // After the launch: the card or the pill shows each new phase.
    function afterLaunch(r, p, target, shown) {
        const d = JSON.parse(coreObject.afterLaunch(JSON.stringify(_record(r)), String(target), String(shown), JSON.stringify(_ctx(r)), Date.now()))
        if (d.kind === "restoreNow") return _finishRestore(d, r, _hosts[String(r.key)] ?? null)
        applyStageState(d.state)
        if (d.kind === "none") { _runOps(d.ops, r); return }
        if (d.kind === "unfold") { _runOps(d.ops, r); return unfold(r, p) }
        if (d.kind === "restoreForEdit") {
            const card = cardOf(r)
            const host = flow.restoreSend(r)
            _hosts[String(r.key)] = host
            if (!d.card) return restoreNow(r, p, host)
            _runOps(d.ops, r)
            return partStep({ key: r.key }, "failedEdit", String(d.target ?? target), () => cards.failedEdit(r, card))
        }
        _runOps(d.ops, r)
        if (d.kind === "pillStep") return pillStep(r, p, d.name, d.target)
        if (d.kind === "part") {
            const card = cardOf(r)
            if (d.name === "sentCard") return cards.sentCard(r, card)
            if (d.name === "removeCard") return cards.removeCard(r, card)
            if (d.name === "restate") return cards.restate(r, card, !!d.atEnd)
        }
    }

    // ---- The path: the card in the reader, or the pill ----

    // A same-account reply in the thread on screen, in a reader that shows: it has its own card.
    // Its row or its preview names the message it answers (SendTracker.hasCard).
    function cardPath(r) {
        return coreObject.cardPath(JSON.stringify(_record(r)), thread, readerShows, !!Window.window?.visible)
    }
    // `r`'s outgoing card while it lives. A card goes with its thread, and the wrapper of a destroyed
    // item is no null: it reads every property as undefined.
    function cardOf(r) {
        const kept = plays[String(r.key)]?.card ?? null
        return (kept && kept.card !== undefined ? kept : null) ?? stack?.outgoingCard?.(r.outbox) ?? null
    }
    // The slot's toast shows `r`'s pill.
    function pillShows(r) {
        const slot = r.slot
        return !!slot?.toast && slot.toast.visible && slot.toastOutbox === r.outbox
    }
    // The pill motions of `r`'s slot: the app's, or its compose window's, whose steps the stage
    // hears too.
    function partsOf(r) {
        const parts = r.slot === flow ? pills : r.slot?.pills ?? null
        if (parts && parts !== pills && !heard.includes(parts)) {
            parts.landed.connect(partLanded)
            heard = heard.concat([parts])
        }
        return parts
    }
    property var heard: []
    // Motion can show now; else a step shows its end state at once.
    function motion() { return !!Window.window?.visible && !modalShows() }
    function pillStepFor(target) { return coreObject.pillStepFor(String(target ?? "")) }

    // S5, then S6 or S16 for a card, or the pill's step.
    function launch(r, p, target) {
        const d = JSON.parse(coreObject.launch(JSON.stringify(_record(r)), String(target), JSON.stringify(_ctx(r)), Date.now()))
        applyStageState(d.state)
        _runOps(d.ops, r)
        if (d.kind === "pillStep") return pillStep(r, p, d.name, d.target)
        if (d.kind === "launchPill") return launchPill(r, p, d.target)
        if (d.kind === "wake") return wakeAt(d.at)
        if (d.kind === "part") {
            if (d.name === "launch") return cards.launch(r, toast)
            if (d.name === "rise") return cards.rise(r, cardOf(r), toast, !!d.atEnd)
            if (d.name === "arrive") return cards.arrive(r, cardOf(r))
        }
    }
    // The pill carries the launch: a card that waited to rise shows its send at once, and a
    // failure or a queue waits until the app can show it.
    function launchPill(r, p, target) {
        const d = JSON.parse(coreObject.launchPill(JSON.stringify(_record(r)), String(target), JSON.stringify(_ctx(r)), Date.now()))
        applyStageState(d.state)
        _runOps(d.ops, r)
        if (d.kind === "pillStep") return pillStep(r, p, d.name, d.target)
    }
    function arrive(r, p, card, target) {
        launched(r)
        pane.stay()
        partStep(p, "arrive", target, () => cards.arrive(r, card))
    }
    // S1b: with Undo send off, the box goes straight into its card.
    function directRise(r, p) {
        const d = JSON.parse(coreObject.directRise(JSON.stringify(_record(r)), JSON.stringify(_ctx(r)), Date.now()))
        applyStageState(d.state)
        _runOps(d.ops, r)
        if (d.kind === "wake") return wakeAt(d.at)
        if (d.kind === "launchPill") return launchPill(r, p, d.target)
        if (d.kind === "part") {
            if (d.name === "arrive") return cards.arrive(r, cardOf(r))
            if (d.name === "directRise") return cards.directRise(r, cardOf(r), flow.replyEditor, !!d.atEnd, () => leaveAnswered(r))
        }
    }
    // A step of the pill in the send's slot, while the pill shows the send, or when a failure or a
    // queue comes after it closed: that news always reaches the person. With no motion, or while
    // another toast holds the slot, the pill takes its end state with none (pillEnd).
    function pillStep(r, p, name, target) {
        const d = JSON.parse(coreObject.pillStep(JSON.stringify(_record(r)), String(name ?? ""), String(target ?? ""), JSON.stringify(_ctx(r)), Date.now()))
        applyStageState(d.state)
        let parts = null
        if (d.connectParts) parts = partsOf(r)
        _runOps(d.ops, r)
        if (d.kind === "part") {
            if (!parts) parts = partsOf(r)
            if (!parts) return
            const slotToast = r.slot?.toast
            if (d.name === "retext") return parts.retext(r, slotToast, String(d.target ?? ""))
            if (d.name === "leave") return parts.leave(r, slotToast, true)
            if (d.name === "queuedPill") return parts.queuedPill(r, slotToast)
            if (d.name === "failPill") return parts.failPill(r, slotToast)
            if (d.name === "sentPill") return parts.sentPill(r, slotToast)
        }
    }
    // What the person must see of a send even when its pill has closed.
    function news(target) { return coreObject.news(String(target ?? "")) }
    // A card's failure or queue in the app's pill too, at once; the send stays with its card. Not
    // over another toast: the card says it.
    function newsPill(r, target) {
        if (!flow.canShowFailures || (toast.visible && flow.toastOutbox !== r.outbox)) return
        pills.jump(r, toast, target)
    }
    // Motion can show in `slot`'s window: the app's (no modal popup over it), or a compose
    // window's.
    function motionIn(slot) { return slot === flow ? motion() : !!slot.visible }
    // The pill as `target` leaves it, at once, in a window that shows: the pill that shows the
    // send, or news that comes after it closed. While another toast holds the slot, news shows
    // when that toast closes (ComposeFlow.toastClosedIn). False while the main window hides:
    // nothing showed, and the send's phase shows when the window shows again (finish()). A
    // compose window that closed shows nothing again.
    function pillEnd(r, target) {
        const d = JSON.parse(coreObject.pillEnd(JSON.stringify(_record(r)), String(target), JSON.stringify(_ctx(r))))
        applyStageState(d.state)
        _runOps(d.ops, r)
        return d.ok
    }
    function partStep(p, name, target, start) {
        const key = Number(p?.key ?? p)
        const d = JSON.parse(coreObject.beginPart(key, String(name), String(target)))
        applyStageState(d.state)
        start()
    }
    // A part's step ended (a part names the send by its key as text).
    function partLanded(key, name) {
        const k = String(key)
        let r = null
        if (tracker) r = tracker.records.find(x => String(x.key) === k) ?? null
        const d = JSON.parse(coreObject.partLanded(k, String(name), JSON.stringify(r ? _record(r) : null)))
        applyStageState(d.state)
        if (d.ignore) return
        if (d.kind === "entered") entered(r ? r.key : Number(k))
        else if (d.kind === "restoreNow") restoreNow(r, null, _hosts[k] ?? null)
        else _runOps(d.ops, r)
        if (d.soon) soon()
    }
    // The pill came in: it counts down, or its send is already on its way.
    function entered(key) {
        const r = tracker ? tracker.recordFor(Number(key)) : null
        const d = JSON.parse(coreObject.entered(JSON.stringify(r ? _record(r) : null)))
        applyStageState(d.state)
        _runOps(d.ops, r)
    }
    // A card's insert (rule 2), in the same GUI step: at the launch the page holds its place,
    // keeps whether it was at its end, and a card that its send rises into waits under its veil
    // for the step that shows it. A card that no step brings (a compose window's reply, a
    // launch that its pill carries) comes with a plain fade. On a later visit the card shows its
    // send's phase; a pill that still carries the send leaves for it.
    function cardAdded(outbox, card) {
        const r = tracker?.recordOf(outbox) ?? null
        if (!r) return
        _cards[String(r.key)] = card
        const d = JSON.parse(coreObject.cardAdded(JSON.stringify(_record(r)), JSON.stringify(_ctx(r)), Date.now()))
        applyStageState(d.state)
        _runOps(d.ops, r)
        if (d.kind === "adopt") { pane.stay(); cards.adopt(r, card) }
        else if (d.kind === "appear") cards.appear(card)
        else if (d.kind === "part" && d.name === "arrive") cards.arrive(r, card)
    }
    // The end state of what `r` shows, with no motion: true when nothing more is to do now.
    function jump(r, p, target, shown) {
        const d = JSON.parse(coreObject.jump(JSON.stringify(_record(r)), String(target), String(shown), JSON.stringify(_ctx(r)), Date.now()))
        applyStageState(d.state)
        _runOps(d.ops, r)
        return d.handled
    }

    // ---- The stage's own steps ----

    // S1 (S1a with `sending`): the box or the sheet folds into the pill.
    function fold(r, sending) {
        const from = composerRect(r)
        const ctx = _ctx(r)
        ctx.fromPresent = from !== null
        const d = JSON.parse(coreObject.fold(JSON.stringify(_record(r)), !!sending, JSON.stringify(ctx), Date.now()))
        applyStageState(d.state)
        if (d.kind === "wake") return wakeAt(d.at)
        if (d.kind === "folded") {
            _runOps(d.ops, r)
            return folded(r.key, !!d.sending)
        }
        if (d.kind === "part") {
            _runOps(d.ops, r)
            if (d.name === "enter") return pills.enter(r, toast)
            return
        }
        if (d.kind === "startFold") {
            _runOps(d.ops, r)
            carried = { key: r.key, origin: r.origin, sending: !!sending, card: from.card, waits: false, went: false, held: false,
                        go: foldGo, land: foldLand }
            if (d.reduced) show(stillA, from.rect)
            else carry(from.rect, stillA, from.rect, "scaleWidth", Qt.point(0, 0.25), layerB, "center", Qt.point(0.18, 0.45))
            take(stillA, from.item, from.source, from.rect, true)
        }
    }
    // The still holds the box: the composer lets the composition go, and the pill opens.
    function foldGo() {
        const c = carried
        const r = tracker.recordFor(c.key)
        const ctx = _ctx(r)
        ctx.carriedOrigin = c.origin
        const d = JSON.parse(coreObject.foldGo(r ? JSON.stringify(_record(r)) : "null", JSON.stringify(ctx), Date.now()))
        applyStageState(d.state)
        if (d.kind === "cancel") return cancelFold()
        if (d.kind !== "proceed") return
        const reduced = !!d.reduced
        c.went = true
        if (d.reply) pane.stay()
        flow.leave(r)
        if (d.reply) {
            c.card?.foldReply(below(c.card))
            if (!reduced) pane.glideNextClamp(Theme.spring.smooth.curve, Theme.spring.smooth.duration * Theme.motionScale)
            c.held = true
            holdReader(true)
        } else {
            dim(1, 0, reduced)
        }
        flow.showPill(r, true)
        // An error that shows keeps the slot: the pill comes after it, and the fold ends here.
        if (!pillShows(r)) return c.land()
        if (reduced) {
            toast.contentItem.opacity = 0
            fade(fadeOut, stillA, 1, 0)
            fade(fadeIn, toast.contentItem, 0, 1)
            return
        }
        // The pill shows only through the shell until it lands.
        toast.surfaceShown = false
        cover(layerB, toast.contentLayer, null)
        c.go = foldMove
        c.waits = true
        grabbing = layerB
        layerB.scheduleUpdate()
        grabWait.restart()
    }
    // The pill is drawn where it is: the shell goes there.
    function foldMove() {
        const to = rectOf(toast.contentItem)
        shell.to = to
        shell.incomingSize = Qt.size(to.width, to.height)
        shell.start()
    }
    function foldLand() {
        const c = carried
        carried = null
        shell.visible = false
        hide(stillA)
        toast.surfaceShown = true
        toast.contentItem.opacity = 1
        uncover(layerB)
        scrim.visible = false
        if (c.held) holdReader(false)
        _endStep(c.key)
        folded(c.key, c.sending)
        soon()
    }
    function cancelFold() {
        const c = carried
        carried = null
        shell.visible = false
        hide(stillA)
        _endStep(c.key)
        soon()
    }
    // The pill shows the send: Send and archive takes its thread away now (the fold is over), and
    // the pill counts down, or the send is on its way.
    function folded(key, sending) {
        const r = tracker.recordFor(key)
        if (!r) return
        const d = JSON.parse(coreObject.folded(JSON.stringify(_record(r)), !!sending, JSON.stringify(_ctx(r))))
        applyStageState(d.state)
        _runOps(d.ops, r)
        if (d.countdown) countdown()
    }
    // A send taken back during its fold keeps its thread.
    function archive(r) {
        const d = JSON.parse(coreObject.archive(JSON.stringify(_record(r)), JSON.stringify(_ctx(r))))
        applyStageState(d.state)
        _runOps(d.ops, r)
    }
    // S15's start: a window does not fold; its pill comes at the ack.
    function windowPill(r, p, target) {
        const ctx = _ctx(r)
        const d = JSON.parse(coreObject.windowPill(JSON.stringify(_record(r)), String(target), JSON.stringify(ctx), Date.now()))
        applyStageState(d.state)
        _runOps(d.ops, r)
        if (d.kind === "part") {
            const parts = partsOf(r)
            if (parts) parts.enter(r, r.slot.toast)
            return
        }
        if (d.countdown) countdown()
    }

    // S3: Undo, pressed while the pill counts down.
    function undoPress(r, p) {
        const d = JSON.parse(coreObject.undoPress(JSON.stringify(_record(r)), JSON.stringify(_ctx(r)), Date.now()))
        applyStageState(d.state)
        if (d.press) r.slot?.toast?.pressUndo()
    }
    // Undo came too late: the press turns back and the send goes on.
    function reverse(r, p) {
        const d = JSON.parse(coreObject.reverse(JSON.stringify(_record(r)), JSON.stringify(_ctx(r))))
        applyStageState(d.state)
        if (!d.animate) return
        r.slot?.toast?.track.fadeOut()
        r.slot?.toast?.glyph.flipBack(false)
    }

    // S4: the pill opens back into the box or the sheet, with the text as sent.
    function unfold(r, p) {
        const d = JSON.parse(coreObject.unfold(JSON.stringify(_record(r)), JSON.stringify(_ctx(r)), Date.now()))
        applyStageState(d.state)
        if (d.kind === "wake") return wakeAt(d.at)
        if (d.kind === "restore") return restoreNow(r, p, flow.restoreSend(r))
        if (d.kind === "startUnfold") {
            carried = { key: r.key, origin: "", host: null, waits: false, went: false, held: false, undim: false,
                        go: unfoldGo, land: unfoldLand }
            const from = onPixels(rectOf(toast.contentItem))
            if (d.reduced) show(stillB, from)
            else carry(from, stillB, from, "center", Qt.point(0, 0.2), layerA, "scaleWidth", Qt.point(0.35, 0.8))
            const inPill = stage.mapToItem(toast.contentLayer, from.x, from.y)
            take(stillB, toast.contentLayer, Qt.rect(inPill.x, inPill.y, from.width, from.height), from, false)
        }
    }
    // The pill's still holds it: the composer takes the composition back in this step.
    function unfoldGo() {
        const c = carried
        const r = tracker.recordFor(c.key)
        const ctx = _ctx(r)
        const start = JSON.parse(coreObject.unfoldGoStart(r ? JSON.stringify(_record(r)) : "null", JSON.stringify(ctx)))
        applyStageState(start.state)
        c.went = true
        const reduced = !!start.reduced
        const answered = start.wantsAnswered && r ? (stack?.cardOf(r.state.message) ?? null) : null
        const before = answered?.height ?? 0
        if (answered) pane.stay()
        const undim = !!start.undim
        if (undim) flow.sheet.dim = false
        const host = r ? flow.restoreSend(r) : null
        if (undim && host !== flow.sheet) flow.sheet.dim = undefined
        toast.quietClose()
        if (!host) {
            carried = null
            shell.visible = false
            hide(stillB)
            const planCtx = _ctx(r)
            planCtx.hostKind = "none"
            const d = JSON.parse(coreObject.unfoldGoPlan(Number(c.key), r ? JSON.stringify(_record(r)) : "null", JSON.stringify(planCtx)))
            if (d.restore && d.quietClose && r?.slot?.toast) r.slot.toast.quietClose()
            applyStageState(d.state)
            _runOps(d.ops, r)
            return soon()
        }
        c.host = host
        c.origin = host === flow.sheet ? "sheet" : "reply"
        c.undim = c.origin === "sheet" && undim
        const planCtx = _ctx(r)
        planCtx.hostKind = c.origin
        planCtx.undim = undim
        planCtx.answeredPresent = !!answered
        planCtx.answeredMatch = !!answered && answered === hostCard()
        const d = JSON.parse(coreObject.unfoldGoPlan(Number(c.key), r ? JSON.stringify(_record(r)) : "null", JSON.stringify(planCtx)))
        applyStageState(d.state)
        if (d.answeredUnfold) {
            answered.unfoldReply(before, below(answered))
            // The page shows the whole box: it is there now, and glides there with the shell.
            const target = stack.replyRevealTarget()
            if (target >= 0) {
                const f = pane.flickable
                const s = target - f.contentY
                f.contentY = target
                if (!d.reduced) pane.glide(s, Theme.spring.shell.curve, Theme.spring.shell.duration * Theme.motionScale)
            }
        }
        if (d.holdReader) {
            c.held = true
            holdReader(true)
        }
        if (d.dim) dim(0, 1, reduced)
        cover(layerA, c.origin === "sheet" ? flow.sheet.contentItem : flow.replyEditor, null)
        c.go = unfoldMove
        c.waits = true
        grabbing = layerA
        layerA.scheduleUpdate()
        grabWait.restart()
    }
    // The composer is drawn where it is now: the shell goes there.
    function unfoldMove() {
        const c = carried
        const item = c.origin === "sheet" ? flow.sheet.contentItem : flow.replyEditor
        const whole = rectOf(item)
        // The shell lands on the part of the box that the reader shows.
        const to = c.origin === "sheet" ? whole : clip(whole, viewport())
        cover(layerA, item, Qt.rect(to.x - whole.x, to.y - whole.y, to.width, to.height))
        if (Theme.motionScale === 0) {
            show(layerA, to)
            fade(fadeOut, stillB, 1, 0)
            fade(fadeIn, layerA, 0, 1)
            return
        }
        shell.to = to
        shell.incomingSize = Qt.size(to.width, to.height)
        shell.start()
    }
    function unfoldLand() {
        const c = carried
        carried = null
        shell.visible = false
        hide(stillB)
        hide(layerA)
        uncover(layerA)
        if (c.held) holdReader(false)
        // The sheet's own dim takes the scrim's place in this frame, at its full strength.
        if (c.undim) {
            flow.sheet.quiet = true
            flow.sheet.dim = undefined
            flow.sheet.quiet = false
        }
        scrim.visible = false
        _endStep(c.key)
        focusBack(c.host)
        mark(c.key, "removed")
        later(() => tracker.release(c.key))
        soon()
    }
    // The composition is back in `host` with no motion.
    function restoreNow(r, p, host) {
        const d = JSON.parse(coreObject.restoreNow(JSON.stringify(_record(r)), !!host, JSON.stringify(_ctx(r))))
        _finishRestore(d, r, host)
    }
    // The composer that holds `r`'s composition now: a restore gives it a new key, not a new draft.
    function holder(r) {
        if (flow.replyState?.draftId === r.draftId) return flow.replyEditor
        if (flow.sheetState?.draftId === r.draftId) return flow.sheet
        return null
    }
    function focusBack(host) {
        if (host === flow.sheet) {
            const body = flow.sheet.bodyEditor
            body.forceActiveFocus()
            body.cursorPosition = body.length
        } else {
            flow.focusReply(flow.replyEditor.editor.length)
        }
    }
    // The answered card that holds the reply box.
    function hostCard() {
        for (let item = flow.replyEditor.parent; item; item = item.parent)
            if (item.foldReply !== undefined) return item
        return null
    }
    // Content follows the card down the page: its height moves, and that content with it.
    function below(card) {
        const bottom = card.mapToItem(stack, 0, card.height).y
        return bottom < stack.height - 1
    }
    // S1b's go: the reply box leaves the answered card with the card's own fold.
    function leaveAnswered(r) {
        const card = hostCard()
        pane.stay()
        flow.leave(r)
        if (!card) return null
        card.foldReply(below(card))
        if (Theme.motionScale > 0) pane.glideNextClamp(Theme.spring.smooth.curve, Theme.spring.smooth.duration * Theme.motionScale)
        return card
    }

    // S2: the pill of each slot counts down from its send's deadline, once a second of its time,
    // and holds while the quit question holds the sends (a hover holds it in the toast itself).
    function countdown() {
        if (!tracker || !flow) return
        const slots = [flow].concat(flow.windowPool ?? [])
        const rows = slots.map(slot => {
            const pill = slot.toast
            if (!pill?.visible || !pill.sendRecord) return { skip: true }
            const r = tracker.recordOf(slot.toastOutbox)
            return {
                skip: false,
                hasRecord: !!r,
                undoMs: Number(r?.undoMs ?? 0),
                undoing: r?.undoing ?? "",
                target: r ? String(tracker.target(r)) : "",
                leftMs: r ? Number(tracker.leftMs(r)) : 0,
                heldMs: Number(r?.heldMs ?? -1),
                foldMs: r ? Number(flow.foldMs(r.origin)) : 0,
                quitHold: !!tracker.quitHold
            }
        })
        const d = JSON.parse(coreObject.countdown(JSON.stringify(rows)))
        for (const u of d.updates ?? []) {
            const pill = slots[u.index]?.toast
            if (!pill) continue
            if (u.active) {
                pill.countdownWindow = u.countdownWindow
                pill.countdownLeft = u.countdownLeft
                pill.held = !!u.held
            } else {
                pill.held = false
            }
        }
        if (d.stop) return countdownTick.stop()
        countdownTick.interval = d.intervalMs
        countdownTick.restart()
    }
    Timer { id: countdownTick; onTriggered: stage.countdown() }

    // ---- Bookkeeping ----

    function _endStep(key) {
        const d = JSON.parse(coreObject.endStep(Number(key)))
        applyStageState(d.state)
    }
    function later(fn) { Qt.callLater(fn) }
    function mark(key, shown) {
        const d = JSON.parse(coreObject.mark(Number(key), String(shown)))
        applyStageState(d.state)
        _runOps(d.ops, null)
    }
    function present(r, how) {
        const d = JSON.parse(coreObject.present(JSON.stringify(_record(r)), String(how)))
        if (d.needed && tracker) later(() => { if (tracker.recordFor(Number(r.key))) tracker.markPresented(Number(r.key), String(how)) })
    }
    // The send leaves its countdown: the list moves its row with motion (rule 5), then the record
    // says so, which moves the row.
    function launched(r) {
        const d = JSON.parse(coreObject.launched(JSON.stringify(_record(r)), JSON.stringify(_ctx(r))))
        applyStageState(d.state)
        _runOps(d.ops, r)
    }
    function letInbox() {
        inboxHold.stop()
        if (!inboxHeld) return
        inboxHeld = false
        if (inbox) inbox.hold = false
    }
    Timer { id: inboxHold; interval: 700; onTriggered: stage.letInbox() }
    function holdReader(on) {
        readerHolds = Math.max(0, readerHolds + (on ? 1 : -1))
        if (reader) reader.hold = readerHolds > 0
    }

    // The soonest time a waiting step can start.
    property real wakeDue: 0
    function wakeAt(at) {
        const d = JSON.parse(coreObject.wakePlan(wake.running, wakeDue, Number(at), Date.now()))
        if (!d.set) return
        wakeDue = d.due
        wake.interval = d.intervalMs
        wake.restart()
    }
    Timer { id: wake; onTriggered: stage.sync() }

    // ---- Geometry ----

    function rectOf(item) {
        const at = item.mapToItem(stage, 0, 0)
        return Qt.rect(at.x, at.y, item.width, item.height)
    }
    function clip(rect, by) {
        const x = Math.max(rect.x, by.x), y = Math.max(rect.y, by.y)
        const right = Math.min(rect.x + rect.width, by.x + by.width), bottom = Math.min(rect.y + rect.height, by.y + by.height)
        return Qt.rect(x, y, Math.max(0, right - x), Math.max(0, bottom - y))
    }
    function viewport() { return pane ? rectOf(pane.flickable) : Qt.rect(0, 0, width, height) }
    // `rect` grown to whole device pixels of the window.
    function onPixels(rect) {
        const k = Window.window?.devicePixelRatio ?? 1
        const x = Math.floor(rect.x * k) / k, y = Math.floor(rect.y * k) / k
        return Qt.rect(x, y, Math.ceil((rect.x + rect.width) * k) / k - x, Math.ceil((rect.y + rect.height) * k) / k - y)
    }
    function inView(item) {
        const r = rectOf(item), v = viewport()
        return r.y >= v.y && r.y + r.height <= v.y + v.height
    }
    // Some of `item` shows in the reader.
    function onScreen(item) {
        const r = rectOf(item), v = viewport()
        return r.y < v.y + v.height && r.y + r.height > v.y
    }
    // Where `r`'s composition shows now.
    function composerRect(r) {
        if (r.origin === "sheet") {
            const form = flow.sheet.contentItem
            if (!flow.sheet.visible || flow.sheetState?.key !== r.key || !form) return null
            const rect = onPixels(rectOf(form))
            const inForm = stage.mapToItem(form, rect.x, rect.y)
            return { item: form, card: null, rect, source: Qt.rect(inForm.x, inForm.y, rect.width, rect.height) }
        }
        if (flow.replyState?.key !== r.key || r.thread !== thread || !readerShows) return null
        const card = hostCard()
        if (!card || !card.visible) return null
        const shown = clip(rectOf(flow.replyEditor), viewport())
        if (shown.width <= 0 || shown.height <= 0) return null
        const rect = onPixels(shown)
        const inCard = stage.mapToItem(card, rect.x, rect.y)
        return { item: card, card, rect, source: Qt.rect(inCard.x, inCard.y, rect.width, rect.height) }
    }
    // The composer of `r` while it holds the composition.
    function composer(r) {
        if (r.origin === "reply") return flow.replyEditor
        if (r.origin === "sheet") return flow.sheet
        return flow.windows.find(w => w.state?.key === r.key)?.form ?? null
    }
    // A modal popup other than the sheet shows: no shell draws over it.
    function modalShows() {
        const overlay = stage.parent
        if (!overlay) return false
        let dims = 0
        for (const child of overlay.children)
            if (child !== stage && child.visible && child.busy === undefined && !String(child).startsWith("QQuickPopupItem"))
                dims++
        return dims > (flow?.sheet?.visible && flow.sheet.dim ? 1 : 0)
    }

    // ---- Snapshots, the shell and the scrim ----

    function take(source, item, inItem, rect, scaled) {
        const ratio = Window.window?.devicePixelRatio ?? 1
        source.sourceItem = item
        source.sourceRect = inItem
        source.textureSize = Qt.size(Math.round(rect.width * ratio), Math.round(rect.height * ratio))
        source.mipmap = scaled
        source.live = false
        carried.waits = true
        grabbing = source
        source.scheduleUpdate()
        grabWait.restart()
    }
    property Item grabbing: null
    Connections {
        target: stage.grabbing
        function onScheduledUpdateCompleted() { stage.grabbed() }
    }
    // A frame that never comes (a window that stopped drawing) holds no step back.
    Timer { id: grabWait; interval: 500; onTriggered: stage.grabbed() }
    Timer { id: goLater; interval: 0; onTriggered: stage.go() }
    function grabbed() {
        if (!grabbing) return
        grabbing = null
        grabWait.stop()
        // Out of the render thread's signal: the step moves in the next turn.
        goLater.restart()
    }
    function go() {
        if (!carried?.waits) return
        carried.waits = false
        carried.go()
    }
    // A live layer of `item` that hides it: only the shell shows it until the step lands.
    function cover(source, item, inItem) {
        const ratio = Window.window?.devicePixelRatio ?? 1
        source.sourceItem = item
        source.sourceRect = inItem ?? Qt.rect(0, 0, 0, 0)
        source.textureSize = inItem ? Qt.size(Math.round(inItem.width * ratio), Math.round(inItem.height * ratio)) : Qt.size(0, 0)
        source.mipmap = true
        source.live = true
        source.hideSource = true
    }
    function uncover(source) {
        source.hideSource = false
        clearLater(source)
    }
    function show(source, rect) {
        source.x = rect.x
        source.y = rect.y
        source.width = rect.width
        source.height = rect.height
        source.opacity = 1
        source.visible = true
    }
    function hide(source) {
        source.visible = false
        clearLater(source)
    }
    function clearLater(source) {
        const taken = source.sourceItem
        clears = clears.concat([() => {
            if (source.sourceItem === taken && !source.hideSource && !source.visible && carried === null) source.sourceItem = null
        }])
    }
    property var clears: []
    Connections {
        target: stage.Window.window
        enabled: stage.clears.length > 0
        function onFrameSwapped() {
            const now = stage.clears
            stage.clears = []
            Qt.callLater(() => { for (const fn of now) fn() })
        }
    }

    ShaderEffectSource { id: stillA; objectName: "sendStillA"; visible: false; live: false }
    ShaderEffectSource { id: stillB; objectName: "sendStillB"; visible: false; live: false }
    ShaderEffectSource { id: layerA; objectName: "sendLayerA"; visible: false }
    ShaderEffectSource { id: layerB; objectName: "sendLayerB"; visible: false }

    Rectangle {
        id: scrim
        objectName: "sendScrim"
        anchors.fill: parent
        z: -1
        color: Theme.scrim
        visible: false
    }
    OpacityAnimator { id: scrimFade; objectName: "sendScrimFade"; target: scrim; easing.type: Easing.BezierSpline }
    function dim(from, to, reduced) {
        scrim.opacity = from
        scrim.visible = true
        scrimFade.from = from
        scrimFade.to = to
        scrimFade.duration = reduced ? 200 : Theme.spring.smooth.duration * Theme.motionScale
        scrimFade.easing.bezierCurve = reduced ? Theme.easing.linear : Theme.spring.smooth.curve
        scrimFade.restart()
    }

    SendShell {
        id: shell
        objectName: "sendShell"
        visible: false
        fromRadius: Theme.radiusXl
        toRadius: Theme.radiusXl
        fromColor: Theme.surfaceRaised
        toColor: Theme.surfaceRaised
        fromLevel: Theme.shadow.popover
        toLevel: Theme.shadow.popover
        spring: Theme.spring.shell
        onFinished: if (stage.carried?.went) stage.carried.land()
    }
    function carry(from, outgoing, outgoingRect, outgoingPlace, outgoingWindow, incoming, incomingPlace, incomingWindow) {
        shell.from = from
        shell.to = from
        shell.outgoing = outgoing
        shell.outgoingSize = Qt.size(outgoingRect.width, outgoingRect.height)
        shell.outgoingPlace = outgoingPlace
        shell.outgoingWindow = outgoingWindow
        shell.incoming = incoming
        shell.incomingPlace = incomingPlace
        shell.incomingWindow = incomingWindow
        shell.t = 0
        shell.visible = true
    }

    OpacityAnimator { id: fadeOut; objectName: "sendFadeOut"; duration: 200; easing.type: Easing.BezierSpline }
    OpacityAnimator {
        id: fadeIn
        objectName: "sendFadeIn"
        duration: 200
        easing.type: Easing.BezierSpline
        onFinished: if (stage.carried?.went) stage.carried.land()
    }
    function fade(animator, target, from, to) {
        animator.target = target
        animator.from = from
        animator.to = to
        animator.easing.bezierCurve = Theme.easing.linear
        animator.restart()
    }
    // The fold or the unfold ends now.
    function endCarried() {
        const c = carried
        grabbing = null
        grabWait.stop()
        if (!c.went) c.go()
        if (carried !== c) return
        shell.finish()
        fadeOut.stop()
        fadeIn.stop()
        scrimFade.stop()
        if (carried === c) c.land()
    }

    // ---- What starts steps, and what ends them ----

    Connections {
        target: stage.tracker
        function onRevisionChanged() {
            const records = stage.tracker.records.map(r => ({
                key: Number(r.key),
                shown: r.shown ?? "",
                presented: r.presented ?? "",
                target: String(stage.tracker.target(r))
            }))
            const d = JSON.parse(coreObject.revision(JSON.stringify(records), !!stage.pane?.flickable?.atYEnd))
            stage.applyStageState(d.state)
            stage.countdown()
            stage.soon()
        }
        function onQuitHoldChanged() { stage.countdown() }
    }
    Connections {
        target: stage.stack
        ignoreUnknownSignals: true
        function onOutgoingCardAdded(outbox, card) { stage.cardAdded(outbox, card) }
    }
    Connections {
        target: stage.cards
        ignoreUnknownSignals: true
        function onLanded(key, step) { stage.partLanded(key, step) }
        function onHoldReader(key, on) { stage.holdReader(on) }
    }
    Connections {
        target: stage.pills
        ignoreUnknownSignals: true
        function onLanded(key, step) { stage.partLanded(key, step) }
    }
    // A step that waited for the toast to close can go.
    Connections {
        target: stage.toast
        function onClosed() { stage.soon() }
    }
    // Send and archive's reply is back in its thread: its record can go.
    Connections {
        target: stage.flow
        function onReplyStateChanged() { stage.restored() }
        function onSheetStateChanged() { stage.restored() }
    }
    function restored() {
        const candidates = []
        for (const key of Object.keys(plays)) {
            const p = plays[key]
            if (!p.waitsRestore) continue
            const r = tracker ? tracker.recordFor(Number(p.key)) : null
            if (r) candidates.push({ key: Number(r.key), draftId: r.draftId ?? "" })
        }
        const ctx = {
            replyDraftId: flow?.replyState ? (flow.replyState.draftId ?? "") : null,
            sheetDraftId: flow?.sheetState ? (flow.sheetState.draftId ?? "") : null
        }
        const d = JSON.parse(coreObject.restored(JSON.stringify(candidates), JSON.stringify(ctx)))
        applyStageState(d.state)
        for (const key of d.release ?? []) later(() => tracker.release(Number(key)))
    }

    // What ends every motion at once (rule 8).
    readonly property real windowWidth: Window.window?.width ?? 0
    readonly property real windowHeight: Window.window?.height ?? 0
    readonly property real readerWidth: pane?.width ?? 0
    readonly property real readerHeight: pane?.height ?? 0
    readonly property real ratio: Window.window?.devicePixelRatio ?? 1
    readonly property bool shows: !!Window.window?.visible
    onWindowWidthChanged: finish()
    onWindowHeightChanged: finish()
    onReaderWidthChanged: finish()
    onReaderHeightChanged: finish()
    onRatioChanged: finish()
    onShowsChanged: finish()
    onThreadChanged: finish()
    onReaderShowsChanged: finish()
    Connections {
        target: Theme
        function onCurrentChanged() { stage.finish() }
        function onMotionScaleChanged() { stage.finish() }
    }
    Connections {
        target: stage.pane
        function onScrolledByHandChanged() {
            if (!stage.pane.scrolledByHand) return
            const steps = Object.keys(stage.plays).map(key => stage.plays[key].step)
            if (coreObject.scrollFinish(JSON.stringify(steps))) stage.finish()
        }
    }
    Connections {
        target: stage.parent
        function onChildrenChanged() { if (!stage.idle && stage.modalShows()) stage.finish() }
    }
}
