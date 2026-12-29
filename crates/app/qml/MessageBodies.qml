import QtQuick
import Mailbox

// The bodies of a MessageStack: which ones download now, the ones that failed, and when they
// download again. MessageStack makes one and keeps its inputs. The rules and state transitions
// live in MessageStackCore (`crates/app-core/src/message_stack.rs`); this keeps the timers,
// state properties, signals and the reader and service calls.
QtObject {
    id: root

    required property var core
    required property ThreadReader reader
    // The reader's scrolling page.
    required property Flickable flickable
    // The stack's cards (MessageStack.liveCards).
    required property var liveCards
    required property var openMessages
    required property var byId
    required property bool offline
    // The stack shows.
    required property bool visible
    // A new thread (MessageStack.firstId).
    required property real firstId

    // Failed downloads belong to this visit. A metadata refresh may have completed some
    // messages in the same batch. Only the missing expanded ones can offer Retry.
    property var failedBodies: ({})
    property real priorityMessage: -1
    property real warmMessage: -1
    property var warmTried: ({})

    function loadingIds() {
        const ids = []
        for (const key in root.byId)
            if (root.byId[key]?.loading) ids.push(Number(key))
        return ids
    }
    function requestExpandedBodies(allowWarm = false) {
        if (!root.core) return
        const cards = []
        for (const card of root.liveCards) {
            cards.push({
                id: card.messageId,
                loading: card.message?.loading === true,
                failed: !!root.failedBodies[card.messageId],
                open: !!root.openMessages[card.messageId],
                unfoldedRow: card.unfoldedRow === true,
                inViewport: card.inViewport === true,
                viewportTop: card.inViewport === true ? card.viewportTop() : 0
            })
        }
        const plan = JSON.parse(root.core.bodyRequestPlan(JSON.stringify({
            hasReader: !!root.reader,
            visible: root.visible,
            offline: root.offline,
            cards: cards,
            priorityMessage: root.priorityMessage,
            warmMessage: root.warmMessage,
            warmTried: root.warmTried,
            moving: !!root.flickable?.moving,
            allowWarm: allowWarm === true,
            dwellRunning: dwell.running
        })))
        if (!plan.call) return
        root.warmMessage = plan.warmMessage
        root.warmTried = plan.warmTried
        if (plan.startDwell) dwell.start()
        root.reader.requestBodies(root.reader.shown, JSON.stringify(plan.ids), plan.warmMessage)
    }
    function viewportChanged() {
        dwell.stop()
        viewportSettle.restart()
    }
    onOpenMessagesChanged: {
        dwell.stop()
        Qt.callLater(requestExpandedBodies)
    }
    onVisibleChanged: Qt.callLater(requestExpandedBodies)
    onOfflineChanged: {
        if (!offline) {
            failedBodies = {}
            warmTried = {}
        }
        Qt.callLater(requestExpandedBodies)
    }
    // The messages changed: a body that came in is no longer a failure.
    onByIdChanged: {
        if (!root.core) return
        const result = JSON.parse(root.core.retainFailedBodies(JSON.stringify(root.failedBodies),
            JSON.stringify(root.loadingIds())))
        if (result.changed) root.failedBodies = result.failed
        Qt.callLater(requestExpandedBodies)
    }
    // A new thread: the failures and the warm downloads were for the last one.
    onFirstIdChanged: {
        priorityMessage = -1
        warmMessage = -1
        warmTried = {}
        failedBodies = {}
    }
    function retryBody(id) {
        if (!root.core) return
        const next = root.core.retryBody(JSON.stringify(root.failedBodies), id, !!root.reader,
            root.byId[id]?.loading === true)
        if (next === "") return
        root.failedBodies = JSON.parse(next)
        root.priorityMessage = id
        root.requestExpandedBodies()
    }
    // Busy bodies (the server asked to wait): when each downloads by itself (Unix ms).
    property var bodyWaits: ({})
    // Downloads again the failed bodies that `mode` says, if the thread is still open.
    function retryWhere(mode) {
        if (!root.core) return
        const result = JSON.parse(root.core.retryWhere(JSON.stringify(root.failedBodies),
            JSON.stringify(root.bodyWaits), mode, Date.now()))
        if (!result.changed) return
        root.failedBodies = result.failed
        Qt.callLater(requestExpandedBodies)
    }

    property list<QtObject> parts: [
        Timer {
            id: dwell
            interval: 350
            onTriggered: root.requestExpandedBodies(true)
        },
        // A fast scroll can pass many cards. Wait for the viewport to settle before replacing
        // pending downloads, while explicit expansion and retry still start immediately.
        Timer {
            id: viewportSettle
            interval: 75
            onTriggered: root.requestExpandedBodies()
        },
        Connections {
            target: root.flickable
            function onMovingChanged() { root.viewportChanged() }
        },
        Connections {
            target: root.reader
            function onPreloadFinished(thread, id) {
                if (root.reader.shown !== thread || root.warmMessage !== id) return
                root.warmMessage = -1
                Qt.callLater(root.requestExpandedBodies)
            }
            function onBodiesUnavailable(thread, json, kind, retryAt) {
                if (root.reader.shown !== thread || !root.core) return
                const result = JSON.parse(root.core.bodiesUnavailable(JSON.stringify(root.failedBodies),
                    JSON.stringify(root.bodyWaits), json, JSON.stringify(root.loadingIds()), kind, retryAt))
                root.failedBodies = result.failed
                root.bodyWaits = result.waits
            }
        },
        // The network came back (old-mail.md R3): an offline body downloads by itself. The account
        // states change when its sync can reach the server again.
        Connections {
            target: MailService
            function onAccountStatesJsonChanged() {
                if (!root.offline) root.retryWhere("offline")
            }
        },
        Timer {
            id: busyWait
            readonly property var plan: root.core
                ? JSON.parse(root.core.busyWaitPlan(JSON.stringify(root.failedBodies),
                    JSON.stringify(root.bodyWaits), Date.now()))
                : ({ times: [], running: false, intervalMs: 0 })
            readonly property var times: plan.times
            running: plan.running
            interval: plan.intervalMs
            onTriggered: root.retryWhere("busy")
        }
    ]
}
