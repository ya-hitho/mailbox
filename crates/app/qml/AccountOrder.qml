import QtQuick
import Mailbox

// Drag and keyboard reorder state for Settings › Accounts.
//
// The drag/reorder state and decision rules live in Mailbox's AccountOrderCore
// (`crates/app-core/src/account_order.rs`). This item keeps the QML row identity, pointer
// handlers, focus calls and the public state properties SettingsPages and tests use.
//
// Hidden Item rather than QtObject: Qt 6.12.0 incremental GC can drop declared properties
// on non-visual objects created while a collection runs (QTBUG-152364).
Item {
    id: root
    visible: false

    AccountOrderCore { id: core }

    required property var accounts
    required property Repeater repeater
    property bool shown: false

    property int fromIndex: -1
    property int toIndex: -1
    property real offsetY: 0
    property real rowHeight: 0
    property real minOffsetY: 0
    property real maxOffsetY: 0
    property real startPointerY: 0
    property int pendingFocusId: -1
    property bool pending: false
    property bool inFlight: false
    property var sentIds: null
    property var queuedIds: null
    readonly property bool active: fromIndex >= 0 && !pending
    readonly property bool holding: fromIndex >= 0

    signal saveFailed(string error)

    function sameIds(a, b) {
        return core.sameIds(JSON.stringify(a ?? null), JSON.stringify(b ?? null))
    }

    function rows() {
        const list = []
        for (let i = 0; i < repeater.count; ++i) {
            const item = repeater.itemAt(i)
            if (item) list.push(item)
        }
        return list
    }

    function _rowGeometry() {
        return JSON.stringify(rows().map(row => ({ y: row.y, height: row.height })))
    }

    function _state() {
        return JSON.stringify({
            fromIndex: fromIndex,
            toIndex: toIndex,
            offsetY: offsetY,
            rowHeight: rowHeight,
            minOffsetY: minOffsetY,
            maxOffsetY: maxOffsetY,
            startPointerY: startPointerY,
            pendingFocusId: pendingFocusId,
            pending: pending,
            inFlight: inFlight,
            sentIds: sentIds,
            queuedIds: queuedIds
        })
    }

    function _sameOptionalIds(a, b) {
        if (a === null || a === undefined) return b === null || b === undefined
        if (b === null || b === undefined) return false
        return sameIds(a, b)
    }

    function _apply(plan) {
        if (!plan) return
        const state = plan.state
        if (state) {
            if (fromIndex !== state.fromIndex) fromIndex = state.fromIndex
            if (toIndex !== state.toIndex) toIndex = state.toIndex
            if (offsetY !== state.offsetY) offsetY = state.offsetY
            if (rowHeight !== state.rowHeight) rowHeight = state.rowHeight
            if (minOffsetY !== state.minOffsetY) minOffsetY = state.minOffsetY
            if (maxOffsetY !== state.maxOffsetY) maxOffsetY = state.maxOffsetY
            if (startPointerY !== state.startPointerY) startPointerY = state.startPointerY
            if (pendingFocusId !== state.pendingFocusId) pendingFocusId = state.pendingFocusId
            if (pending !== state.pending) pending = state.pending
            if (inFlight !== state.inFlight) inFlight = state.inFlight
            if (!_sameOptionalIds(sentIds, state.sentIds)) sentIds = state.sentIds
            if (!_sameOptionalIds(queuedIds, state.queuedIds)) queuedIds = state.queuedIds
        }
        if (plan.saveFailed !== null && plan.saveFailed !== undefined && plan.saveFailed !== "")
            saveFailed(plan.saveFailed)
        if (plan.send !== null && plan.send !== undefined)
            MailService.reorderAccounts(JSON.stringify(plan.send))
    }

    function dispatch(ids) {
        _apply(JSON.parse(core.dispatch(_state(), JSON.stringify(ids ?? []))))
    }

    function begin(index, row, pointerInRowY) {
        _apply(JSON.parse(core.begin(_state(), _rowGeometry(), index, !!row,
            row ? row.y : 0, row ? row.height : 0, pointerInRowY)))
    }

    function update(deltaY) {
        _apply(JSON.parse(core.update(_state(), _rowGeometry(), deltaY)))
    }

    function commit() {
        _apply(JSON.parse(core.commit(_state(), JSON.stringify(accounts ?? []), _rowGeometry())))
    }

    function clearDrag() {
        _apply(JSON.parse(core.clearDrag(_state())))
    }

    function cancel() {
        _apply(JSON.parse(core.cancel(_state())))
    }

    function resetForLeave() {
        _apply(JSON.parse(core.resetForLeave(_state())))
    }

    function focusHandle(id) {
        const idx = core.focusIndex(JSON.stringify(accounts ?? []), id, shown)
        const row = idx >= 0 ? repeater.itemAt(idx) : null
        if (row && row.dragHandleItem) {
            row.dragHandleItem.forceActiveFocus(Qt.TabFocusReason)
            return true
        }
        return false
    }

    function restoreFocus(item) {
        if (!item) return
        const handle = item.dragHandleItem
        if (core.restoreFocus(pendingFocusId, !!item.modelData, item.modelData?.id ?? -1,
                !!handle, shown) && handle)
            handle.forceActiveFocus(Qt.TabFocusReason)
    }

    function rowOffset(index) {
        return core.rowOffset(holding, fromIndex, toIndex, offsetY, rowHeight, index)
    }

    function rowDropEdge(index) {
        return core.rowDropEdge(active, fromIndex, toIndex, index)
    }

    function moveBy(accountId, delta) {
        _apply(JSON.parse(core.moveBy(_state(), JSON.stringify(accounts ?? []), accountId, delta)))
    }

    function onSaved(error) {
        _apply(JSON.parse(core.onSaved(_state(), error ?? "", JSON.stringify(accounts ?? []))))
    }

    onShownChanged: _apply(JSON.parse(core.shownChanged(_state(), shown)))

    onAccountsChanged: {
        const plan = JSON.parse(core.accountsChanged(_state(), JSON.stringify(accounts ?? [])))
        _apply(plan)
        if (plan.focusId >= 0) {
            const id = plan.focusId
            focusHandle(id)
            Qt.callLater(() => {
                const retry = JSON.parse(core.focusRetry(_state(), id))
                if (retry.focus) focusHandle(id)
                _apply(retry)
            })
        }
    }
}
