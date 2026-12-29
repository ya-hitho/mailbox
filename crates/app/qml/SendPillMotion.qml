import QtQuick
import QtQuick.Templates as T
import Mailbox
import Mailbox.Ui

// The send pill in motion (artboards SendStates): it says in place what happens to a send, says
// Sent with its drawn check, not sent or queued, comes in and leaves. One moves the main window's
// pill (SendStage.pills); each compose window has its own (`windowMode`), whose Sent and queued
// pills end that window's send. The flow writes what a pill says (`pillContent`, `retextSlot`),
// and SendStage picks the step.
// A new sentence goes through one shell (SendShell) over the pill: the pill keeps its center and
// height while its width moves on the quick spring, the old words fade out over d - 100 … d and
// the new ones in over d - 80 … d + 80 (d: the quick spring at 90 %). The pill's own surface and
// words wait under the shell and show again in the frame it lands. A closed pill comes in with
// its words instead. At reduced motion every step is a 200 ms cross-fade.
Item {
    id: root

    // The pill motion state, timings, windows and effect ops live in Mailbox's SendPillMotionCore
    // (`crates/app-core/src/send_pill_motion.rs`). This item keeps the QML tree, item geometry
    // reads, animations and their targets, timers, QML object identity and localized text.
    SendPillMotionCore { id: coreObject }

    // The flow (ComposeFlow) whose pills these are.
    property var flow
    // A compose window's pill: it ends its own steps when its window changes size, ratio or
    // visibility, and its Sent and queued pills end with the window's send (finishSent).
    property bool windowMode: false
    // A step runs, or a pill leaves: a capture waits.
    readonly property bool busy: current !== null
    // A step that SendStage started is over, at its end or cut short; `step` names its function.
    signal landed(string key, string step)

    // How long a pill stays after its sentence: Sent (in a compose window, then the window goes)
    // and queued. Hover and focus hold the time, as a toast's.
    readonly property int sentLife: Math.round(coreObject.sentLife(windowMode))
    readonly property int queuedLife: Math.round(coreObject.queuedLife())

    // Over the toasts of its window: a compose window's own, else the flow's. A part that a
    // property holds has no parent of its own to find a window by.
    readonly property Item overlay: windowMode ? T.Overlay.overlay : flow ? flow.T.Overlay.overlay : null
    onOverlayChanged: if (overlay) parent = overlay
    Component.onCompleted: if (overlay) parent = overlay
    anchors.fill: parent
    enabled: false
    z: 1
    // Only while its shell or its cross-fade draws over the pill: a visible child of the overlay
    // under the pointer keeps the swipes and Ctrl+wheel from the items under it, as an open popup
    // does. A pill that comes in or leaves moves its own card.
    visible: busy && drawing
    property bool drawing: false

    // The step that runs, or null: { key, outbox, name, target, record, slot, toast, content,
    // phase, since, span, from, fromSize, shelled, external }. phase: grab (the old words are
    // being taken), move, out (the pill leaves), done (it lands in the next turn). `since`: the new
    // words showed, and `span`: the time of the motion that brings them. `shelled`: the new words
    // come through the shell, else through the fade.
    property var current: null
    // The pill's time after its sentence: { record, slot, toast }, the ms it has left and since
    // when it runs. Kept on this item (QTBUG-152364).
    property var held: null
    property real heldLeft: 0
    property real heldSince: 0
    // Counts the steps that took the contents: a source lets go only when no later step took it.
    property int taken: 0
    // Work that waits for the next frame on screen.
    property var afterFrame: []
    // The part itself calls the flow, which changes the slot: that is no other toast.
    property bool acting: false
    // The step whose motion runs: an animator that was stopped can still report its end, late.
    property var moving: null
    // The toast whose rim this part lit: the light goes when that toast closes, whoever closes it.
    property var litToast: null

    readonly property real dpr: Window.window?.devicePixelRatio ?? 1
    readonly property bool motion: Theme.motionScale > 0
    // d, before motionScale.
    readonly property real d: coreObject.springD(Theme.spring.quick.response, Theme.spring.quick.damping, Theme.spring.quick.duration, 0.9)
    // The pill's card in this part's coordinates, as it is now: its popup item sits in the
    // overlay that this part fills.
    readonly property rect pill: {
        const card = current?.toast.contentItem ?? null
        const item = card?.parent ?? null
        return item ? Qt.rect(item.x + card.x, item.y + card.y, card.width, card.height) : Qt.rect(0, 0, 0, 0)
    }
    readonly property size layerSize: {
        const layer = current?.toast.contentLayer ?? null
        return layer ? Qt.size(layer.width, layer.height) : Qt.size(0, 0)
    }

    // ---- QML object tokens (core state carries indices; QML owns item identity) ----

    property var _objects: []
    property int _depth: 0
    property int _afterFrameCount: 0

    function _intern(obj) {
        if (obj === null || obj === undefined) return null
        for (let i = 0; i < _objects.length; ++i)
            if (_objects[i] === obj) return String(i)
        for (let i = 0; i < _objects.length; ++i)
            if (_objects[i] === null || _objects[i] === undefined) {
                _objects[i] = obj
                return String(i)
            }
        _objects.push(obj)
        return String(_objects.length - 1)
    }
    function _resolve(token) {
        if (token === null || token === undefined || token === "" || token === "null") return null
        const at = Number(token)
        return at >= 0 && at < _objects.length ? _objects[at] ?? null : null
    }
    function _pruneLive() {
        const live = JSON.parse(coreObject.liveTokens())
        const keep = {}
        for (const token of live) keep[String(token)] = true
        for (let i = 0; i < _objects.length; ++i)
            if (_objects[i] !== null && _objects[i] !== undefined && !keep[String(i)]) _objects[i] = null
    }
    function _json(value) { return JSON.stringify(value ?? null) }

    function _recordPayload(record, toast) {
        const slot = record?.slot ?? null
        return {
            token: _intern(record),
            key: record?.key !== undefined && record?.key !== null ? String(record.key) : "",
            outbox: record?.outbox !== undefined && record?.outbox !== null ? Number(record.outbox) : -1,
            slot: _intern(slot),
        }
    }
    function _contentPayload(content) {
        return {
            token: _intern(content),
            message: String(content?.message ?? ""),
            icon: String(content?.icon ?? ""),
            action: String(content?.action ?? ""),
            tone: String(content?.tone ?? ""),
        }
    }
    function _ctxFor(toast, slot) {
        const quick = Theme.spring.quick
        const snappy = Theme.spring.snappy
        const p = root.pill
        return {
            motionScale: Theme.motionScale,
            motion: Theme.motionScale > 0,
            dpr: root.dpr,
            quick: { response: quick.response, damping: quick.damping, duration: quick.duration },
            snappy: { duration: snappy.duration },
            windowMode: root.windowMode,
            acting: root.acting,
            slotPresent: slot !== null && slot !== undefined,
            toastVisible: !!(toast && toast.visible),
            slotOutbox: slot ? Number(slot.toastOutbox ?? -1) : -1,
            toastPaused: !!(toast && toast.paused),
            toastHeld: !!(toast && toast.held),
            toastMessage: toast ? String(toast.message ?? "") : "",
            toastIcon: toast ? String(toast.icon ?? "") : "",
            toastAction: toast ? String(toast.action ?? "") : "",
            toastTone: toast ? String(toast.tone ?? "") : "",
            toastCounting: !!(toast && toast.counting),
            pill: { x: p.x, y: p.y, width: p.width, height: p.height },
            layerWidth: toast?.contentLayer?.width ?? 0,
            layerHeight: toast?.contentLayer?.height ?? 0,
        }
    }
    function _ctxCurrent() {
        return _json(_ctxFor(current?.toast ?? null, current?.slot ?? null))
    }

    // ---- State mirror and op application ----

    function _stepFrom(raw) {
        return {
            _id: raw.id,
            key: raw.key,
            outbox: raw.outbox,
            name: raw.name,
            target: raw.target,
            record: _resolve(raw.record),
            slot: _resolve(raw.slot),
            toast: _resolve(raw.toast),
            content: _resolve(raw.content),
            phase: raw.phase,
            since: raw.since,
            span: raw.span,
            from: Qt.rect(raw.from.x, raw.from.y, raw.from.width, raw.from.height),
            fromSize: Qt.size(raw.fromSize.width, raw.fromSize.height),
            shelled: !!raw.shelled,
            external: !!raw.external,
        }
    }
    function _syncState(state) {
        if (!state) return
        const raw = state.current
        if (!raw) {
            if (current !== null) current = null
        } else if (!current || current._id !== raw.id) {
            current = _stepFrom(raw)
        } else {
            current.key = raw.key
            current.outbox = raw.outbox
            current.name = raw.name
            current.target = raw.target
            current.record = _resolve(raw.record)
            current.slot = _resolve(raw.slot)
            current.toast = _resolve(raw.toast)
            current.content = _resolve(raw.content)
            current.phase = raw.phase
            current.since = raw.since
            current.span = raw.span
            current.from = Qt.rect(raw.from.x, raw.from.y, raw.from.width, raw.from.height)
            current.fromSize = Qt.size(raw.fromSize.width, raw.fromSize.height)
            current.shelled = !!raw.shelled
            current.external = !!raw.external
        }
        const rawHeld = state.held
        if (!rawHeld) {
            if (held !== null) held = null
        } else if (!held || held._id !== rawHeld.id) {
            held = {
                _id: rawHeld.id,
                record: _resolve(rawHeld.record),
                slot: _resolve(rawHeld.slot),
                toast: _resolve(rawHeld.toast),
            }
        }
        if (heldLeft !== Number(state.heldLeft ?? 0)) heldLeft = Number(state.heldLeft ?? 0)
        if (heldSince !== Number(state.heldSince ?? 0)) heldSince = Number(state.heldSince ?? 0)
        if (taken !== Number(state.taken ?? 0)) taken = Number(state.taken ?? 0)
        if (drawing !== !!state.drawing) drawing = !!state.drawing
        const nextLit = _resolve(state.litToast)
        if (litToast !== nextLit) litToast = nextLit
        const nextMoving = state.moving !== null && state.moving !== undefined && current && state.moving === current._id
            ? current : null
        if (moving !== nextMoving) moving = nextMoving
        _afterFrameCount = Number(state.afterFrameCount ?? 0)
    }
    function _applyJson(text) {
        _apply(JSON.parse(text))
    }
    function _apply(d) {
        if (!d) return
        _syncState(d.state)
        _depth++
        try {
            for (const op of d.ops ?? []) _runOp(op)
        } finally {
            _depth--
        }
        if (_depth === 0) _pruneLive()
    }
    function _flowCall(fn) {
        acting = true
        try {
            fn()
        } finally {
            acting = false
        }
    }
    function _curve(value) {
        if (value === "linear") return Theme.easing.linear
        if (value === "snappy") return Theme.spring.snappy.curve
        return value
    }
    function _runOp(op) {
        const kind = String(op.op ?? "")
        if (kind === "grab") {
            const toast = _resolve(op.toast)
            if (!toast) return
            const layer = toast.contentLayer
            before.sourceItem = layer
            before.sourceRect = Qt.rect(0, 0, op.layerWidth, op.layerHeight)
            before.width = op.layerWidth
            before.height = op.layerHeight
            before.textureSize = Qt.size(op.textureWidth, op.textureHeight)
            before.opacity = 1
            if (op.shelled) {
                const from = Qt.rect(op.from.x, op.from.y, op.from.width, op.from.height)
                shell.from = from
                shell.to = from
                shell.outgoing = before
                shell.outgoingSize = Qt.size(op.layerWidth, op.layerHeight)
                shell.outgoingWindow = Qt.point(op.outgoingWindow[0], op.outgoingWindow[1])
                shell.incoming = before
                shell.incomingSize = Qt.size(0, 0)
                shell.t = 0
                shell.visible = true
                toast.surfaceShown = false
            } else {
                after.sourceItem = layer
                after.hideSource = true
                after.opacity = 0
                words.visible = true
            }
            before.scheduleUpdate()
        } else if (kind === "setAfterSource") {
            const toast = _resolve(op.toast)
            if (!toast) return
            after.sourceItem = toast.contentLayer
            after.hideSource = true
        } else if (kind === "shellIncoming") {
            shell.to = Qt.binding(() => root.pill)
            shell.incoming = after
            shell.incomingSize = Qt.binding(() => root.layerSize)
            shell.incomingWindow = Qt.point(op.window[0], op.window[1])
        } else if (kind === "seal") {
            for (const look of [sealRing, sealHalo]) {
                look.from = Qt.rect(op.from.x, op.from.y, op.from.width, op.from.height)
                look.to = Qt.binding(() => root.pill)
                look.opacity = 0
                look.visible = true
                look.start()
            }
            sealRingIn.duration = sealHaloIn.duration = op.inDuration
            sealRingOut.duration = sealHaloOut.duration = op.outDuration
            sealRingOut.easing.bezierCurve = sealHaloOut.easing.bezierCurve = op.curve
            sealing.start()
        } else if (kind === "shellStart") {
            shell.start()
        } else if (kind === "crossfadeStart") {
            crossfade.start()
        } else if (kind === "check") {
            const toast = _resolve(op.toast)
            if (toast && toast.glyph) {
                toast.glyph.draw(op.drawDelay)
                toast.glyph.pop(op.popDelay)
            }
        } else if (kind === "arrival") {
            const toast = _resolve(op.toast)
            if (!toast) return
            const card = toast.contentItem
            arrivalFade.target = card
            arrivalRise.target = card
            arrivalFade.duration = arrivalRise.duration = op.duration
            const curve = _curve(op.curve)
            arrivalFade.easing.bezierCurve = arrivalRise.easing.bezierCurve = curve
            arrivalRise.from = op.from
            card.opacity = 0
            card.y = op.from
            if (op.check) {
                toast.glyph.draw(op.check.drawDelay)
                toast.glyph.pop(op.check.popDelay)
            }
            arrival.start()
        } else if (kind === "departure") {
            const toast = _resolve(op.toast)
            if (!toast) return
            const card = toast.contentItem
            departureFade.target = card
            departureDrop.target = card
            departureFade.duration = departureDrop.duration = op.duration
            const curve = _curve(op.curve)
            departureFade.easing.bezierCurve = departureDrop.easing.bezierCurve = curve
            departureDrop.to = op.dropTo
            departure.start()
        } else if (kind === "stopStepAnimations") {
            crossfade.stop()
            arrival.stop()
            departure.stop()
        } else if (kind === "reveal") {
            const toast = _resolve(op.toast)
            sealing.stop()
            if (toast) toast.surfaceShown = true
            after.hideSource = false
            shell.visible = false
            sealRing.visible = false
            sealHalo.visible = false
            words.visible = false
        } else if (kind === "flowRetextSlot") {
            const slot = _resolve(op.slot)
            const record = _resolve(op.record)
            const content = _resolve(op.content)
            _flowCall(() => flow.retextSlot(slot, record, content))
        } else if (kind === "flowQuietClose") {
            const toast = _resolve(op.toast)
            if (toast) _flowCall(() => toast.quietClose())
        } else if (kind === "flowFinishSent") {
            const slot = _resolve(op.slot)
            if (slot) _flowCall(() => flow.finishSent(slot))
        } else if (kind === "setEdge") {
            const toast = _resolve(op.toast)
            if (toast) toast.edge = String(op.edge ?? "")
        } else if (kind === "rest") {
            const toast = _resolve(op.toast)
            if (toast && toast.contentItem) {
                toast.contentItem.opacity = 1
                toast.contentItem.y = 0
            }
        } else if (kind === "glyphFinish") {
            const toast = _resolve(op.toast)
            if (toast && toast.glyph) toast.glyph.finish()
        } else if (kind === "holdTimerRestart") {
            holdTimer.interval = op.interval
            holdTimer.restart()
        } else if (kind === "holdTimerStop") {
            holdTimer.stop()
        } else if (kind === "deferEnd") {
            endSoonTimer.restart()
        } else if (kind === "deferRelease") {
            releaseTimer.restart()
        } else if (kind === "clearSources") {
            before.sourceItem = null
            after.sourceItem = null
        } else if (kind === "landed") {
            root.landed(String(op.key ?? ""), String(op.step ?? ""))
        }
    }

    // ---- Public steps (called by SendStage, ComposeFlow and ComposeWindow) ----

    function finish() { _finishNow() }
    function _finishNow() {
        _applyJson(coreObject.finish(_ctxCurrent(), Date.now()))
    }
    function stopHold() {
        _applyJson(coreObject.stopHold())
    }
    function _begin(record, toast, name, target) {
        _finishNow()
        // A step that the landing started at once is over too: this one takes the pill.
        _finishNow()
        const ctx = _ctxFor(toast, record?.slot ?? null)
        _applyJson(coreObject.begin(_json(_recordPayload(record, toast)), String(_intern(toast)),
                                   String(name), String(target), _json(ctx), Date.now()))
    }
    function _say(record, toast, name, target) {
        _begin(record, toast, name, target)
        const content = flow.pillContent(record, target)
        _applyJson(coreObject.sayContent(_json(_contentPayload(content)), _ctxCurrent(), Date.now()))
    }
    function enter(record, toast) {
        _begin(record, toast, "enter", "pending")
        _flowCall(() => flow.showPill(record, true))
        _applyJson(coreObject.enterContinue(_ctxCurrent(), Date.now()))
    }
    function retext(record, toast, target) { _say(record, toast, "retext", target) }
    function sentPill(record, toast) { _say(record, toast, "sentPill", "delivered") }
    function failPill(record, toast) { _say(record, toast, "failPill", "failed") }
    function queuedPill(record, toast) { _say(record, toast, "queuedPill", "queued") }
    function leave(record, toast, removed) {
        _begin(record, toast, "leave", removed ? "removed" : "gone")
        _applyJson(coreObject.leaveContinue(!!removed, _ctxCurrent(), Date.now()))
    }
    function jump(record, toast, target) {
        _finishNow()
        _applyJson(coreObject.stopHold())
        const t = String(target ?? "")
        const kind = String(coreObject.jumpKind(t))
        const recordPayload = _recordPayload(record, toast)
        const toastToken = String(_intern(toast))
        if (kind === "pending") {
            _flowCall(() => flow.showPill(record, true))
            _applyJson(coreObject.jumpPendingAfterShow(_json(recordPayload), toastToken,
                                                       _json(_ctxFor(toast, record?.slot ?? null)), Date.now()))
        } else if (kind === "content") {
            const content = flow.pillContent(record, t)
            const contentPayload = _contentPayload(content)
            const ctx = _ctxFor(toast, record?.slot ?? null)
            if (coreObject.jumpNeedsRetext(_json(recordPayload), _json(contentPayload), _json(ctx)))
                _flowCall(() => flow.retextSlot(record.slot, record, content))
            _applyJson(coreObject.jumpSettle(_json(recordPayload), toastToken, t,
                                             _json(_ctxFor(toast, record?.slot ?? null)), Date.now()))
        } else {
            _applyJson(coreObject.jumpOther(_json(recordPayload), toastToken,
                                            _json(_ctxFor(toast, record?.slot ?? null)), Date.now()))
        }
    }
    function land() {
        _applyJson(coreObject.land(_ctxCurrent(), Date.now()))
    }
    function gone() {
        _applyJson(coreObject.gone(_ctxCurrent(), Date.now()))
    }
    function swap() {
        _applyJson(coreObject.swap(_ctxCurrent(), Date.now()))
    }
    function holdOver() {
        const h = held
        _applyJson(coreObject.holdOver(_json(_ctxFor(h?.toast ?? null, h?.slot ?? null)), Date.now()))
    }
    function _windowChanged() {
        _applyJson(coreObject.windowChanged(_ctxCurrent(), Date.now()))
    }

    Timer {
        id: holdTimer
        onTriggered: root.holdOver()
    }
    Timer {
        id: endSoonTimer
        interval: 0
        onTriggered: root._applyJson(coreObject.deferredEnd())
    }
    Timer {
        id: releaseTimer
        interval: 0
        onTriggered: root._applyJson(coreObject.deferredRelease())
    }

    Connections {
        target: root.held?.toast ?? null
        function onPausedChanged() {
            const h = root.held
            root._applyJson(coreObject.heldPausedChanged(
                root._json(root._ctxFor(h?.toast ?? null, h?.slot ?? null)), Date.now()))
        }
        function onVisibleChanged() {
            const h = root.held
            root._applyJson(coreObject.heldVisibleChanged(
                root._json(root._ctxFor(h?.toast ?? null, h?.slot ?? null))))
        }
    }
    Connections {
        target: root.litToast
        // A pill that its slot showed again as the toast closed (one that another toast covered)
        // keeps the light it took then.
        function onClosed() {
            const toast = root.litToast
            if (!toast) return
            root._applyJson(coreObject.litToastClosed(root._json(root._ctxFor(toast, null))))
        }
    }
    Connections {
        target: root.held?.slot ?? null
        function onToastOutboxChanged() {
            const h = root.held
            root._applyJson(coreObject.heldSlotOutboxChanged(
                root._json(root._ctxFor(h?.toast ?? null, h?.slot ?? null))))
        }
    }
    // Another toast takes the slot, or the pill closes or moves, while a step runs.
    Connections {
        target: root.current?.slot ?? null
        function onToastOutboxChanged() {
            const c = root.current
            root._applyJson(coreObject.currentSlotOutboxChanged(
                root._json(root._ctxFor(c?.toast ?? null, c?.slot ?? null))))
        }
    }
    Connections {
        target: root.current?.toast ?? null
        function onVisibleChanged() {
            const c = root.current
            root._applyJson(coreObject.currentToastVisibleChanged(
                root._json(root._ctxFor(c?.toast ?? null, c?.slot ?? null))))
        }
        function onParentChanged() {
            const c = root.current
            root._applyJson(coreObject.currentToastParentChanged(
                root._json(root._ctxFor(c?.toast ?? null, c?.slot ?? null)), Date.now()))
        }
    }
    Connections {
        target: root.windowMode ? root.Window.window : null
        function onWidthChanged() { root._windowChanged() }
        function onHeightChanged() { root._windowChanged() }
        function onDevicePixelRatioChanged() { root._windowChanged() }
        function onVisibleChanged() { root._windowChanged() }
    }
    Connections {
        target: root._afterFrameCount > 0 ? root.Window.window : null
        function onFrameSwapped() {
            root._applyJson(coreObject.frameSwapped())
        }
    }
    Connections {
        target: before
        function onScheduledUpdateCompleted() { root.swap() }
    }

    // The seal's look on the shell's way: SendEdge's 1 px ring and its halo (blur 8, spread 0 to 4).
    Item {
        id: ringLook
        visible: false
        readonly property var layers: []
        readonly property var rings: [{ width: 1, color: Theme.sendSeal }]
        readonly property color highlight: "transparent"
    }
    Item {
        id: haloFrom
        visible: false
        readonly property var layers: [{ x: 0, y: 0, blur: 8, spread: 0, color: Theme.sendHalo }]
        readonly property var rings: []
        readonly property color highlight: "transparent"
    }
    Item {
        id: haloTo
        visible: false
        readonly property var layers: [{ x: 0, y: 0, blur: 8, spread: 4, color: Theme.sendHalo }]
        readonly property var rings: []
        readonly property color highlight: "transparent"
    }

    SendShell {
        id: sealHalo
        visible: false
        spring: Theme.spring.quick
        fromRadius: Theme.radiusXl
        toRadius: Theme.radiusXl
        fromColor: "transparent"
        toColor: "transparent"
        fromLevel: haloFrom
        toLevel: haloTo
        // A texture only to sample: no content shows (its size is 0).
        outgoing: before
        incoming: before
    }
    SendShell {
        id: shell
        visible: false
        spring: Theme.spring.quick
        fromRadius: Theme.radiusXl
        toRadius: Theme.radiusXl
        fromColor: Theme.surfaceRaised
        toColor: Theme.surfaceRaised
        fromLevel: Theme.shadow.popover
        toLevel: Theme.shadow.popover
        outgoingPlace: "topLeft"
        incomingPlace: "topLeft"
        onFinished: root.land()
    }
    SendShell {
        id: sealRing
        visible: false
        spring: Theme.spring.quick
        fromRadius: Theme.radiusXl
        toRadius: Theme.radiusXl
        fromColor: "transparent"
        toColor: "transparent"
        fromLevel: ringLook
        toLevel: ringLook
        outgoing: before
        incoming: before
    }
    // The words of a step at reduced motion, where the pill is: the old ones fade out over the
    // new ones. At full motion they are the shell's two contents.
    Item {
        id: words
        visible: false
        x: root.pill.x
        y: root.pill.y
        width: root.pill.width
        height: root.pill.height
        clip: true

        ShaderEffectSource {
            id: before
            live: false
        }
        ShaderEffectSource {
            id: after
            width: root.layerSize.width
            height: root.layerSize.height
            textureSize: Qt.size(Math.round(width * root.dpr), Math.round(height * root.dpr))
        }
    }

    // The seal: the edge lights over 96 ms, then lets go over 224 ms (SendEdge's).
    ParallelAnimation {
        id: sealing
        SequentialAnimation {
            OpacityAnimator { id: sealRingIn; target: sealRing; from: 0; to: 1; duration: 96 * Theme.motionScale }
            OpacityAnimator {
                id: sealRingOut
                target: sealRing
                from: 1
                to: 0
                duration: 224 * Theme.motionScale
                easing.type: Easing.BezierSpline
                easing.bezierCurve: [0.2, 0, 0, 1, 1, 1]
            }
        }
        SequentialAnimation {
            OpacityAnimator { id: sealHaloIn; target: sealHalo; from: 0; to: 1; duration: 96 * Theme.motionScale }
            OpacityAnimator {
                id: sealHaloOut
                target: sealHalo
                from: 1
                to: 0
                duration: 224 * Theme.motionScale
                easing.type: Easing.BezierSpline
                easing.bezierCurve: [0.2, 0, 0, 1, 1, 1]
            }
        }
    }
    ParallelAnimation {
        id: crossfade
        OpacityAnimator { target: before; from: 1; to: 0; duration: 200 }
        OpacityAnimator { target: after; from: 0; to: 1; duration: 200 }
        onFinished: root.land()
    }
    ParallelAnimation {
        id: arrival
        OpacityAnimator { id: arrivalFade; from: 0; to: 1; easing.type: Easing.BezierSpline }
        YAnimator { id: arrivalRise; to: 0; easing.type: Easing.BezierSpline }
        onFinished: root.land()
    }
    ParallelAnimation {
        id: departure
        OpacityAnimator { id: departureFade; from: 1; to: 0; easing.type: Easing.BezierSpline }
        YAnimator { id: departureDrop; from: 0; easing.type: Easing.BezierSpline }
        onFinished: root.gone()
    }
}
