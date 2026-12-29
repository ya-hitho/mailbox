import QtQuick
import Mailbox
import Mailbox.Ui

// Keep the native forms' raw inputs and request identity while another workspace is active.
// Only a write acknowledgement can release a pending navigation.
Item {
    id: drafts
    CalendarEditorsCore { id: core }
    required property var model
    required property var snapshotForm
    required property bool persistent
    signal suspendForm(string kind)
    signal leaveReady(string destination)

    property var retained: null
    property bool suspending: false
    property bool leaveApproved: false
    property bool writing: false
    property bool readFailed: false
    property bool reading: false
    property var acknowledgements: []
    property var failedWrite: null
    readonly property bool recoveryNeeded: readFailed || failedWrite !== null
    property string destination: ""
    property string savedKey: ""
    property string writingKey: ""
    property string writingJson: ""

    function _state(form) {
        const snapshot = form !== undefined ? form : snapshotForm()
        return {
            persistent, hasRead: typeof model.readWorkspaceDraft === "function",
            hasSave: typeof model.saveWorkspaceDraft === "function",
            retained, snapshot, suspending, leaveApproved, writing, readFailed, reading,
            acknowledgements, failedWrite, destination, savedKey, writingKey, writingJson
        }
    }
    function read() {
        const plan = JSON.parse(core.workspaceRead(JSON.stringify(_state(null))))
        if (plan.action !== "read") return
        reading = true
        model.readWorkspaceDraft()
    }
    function enqueue(command) {
        const plan = JSON.parse(core.workspaceEnqueue(JSON.stringify(_state(null)), JSON.stringify(command ?? {})))
        acknowledgements = plan.acknowledgements
        model.saveWorkspaceDraft(plan.key, plan.json)
    }
    function retryRecovery() {
        const plan = JSON.parse(core.workspaceRetry(JSON.stringify(_state(null))))
        if (plan.action === "enqueue") {
            failedWrite = plan.failedWrite
            acknowledgements = plan.acknowledgements
            model.saveWorkspaceDraft(plan.key, plan.json)
        } else if (plan.action === "read") {
            reading = true
            model.readWorkspaceDraft()
        }
    }
    function suspend(snapshot = snapshotForm()) {
        const plan = JSON.parse(core.workspaceSuspend(snapshot ? JSON.stringify(snapshot) : ""))
        if (plan.action !== "suspend") return
        retained = plan.retained
        suspending = plan.suspending
        suspendForm(plan.kind)
    }
    function cancelLeave() {
        const plan = JSON.parse(core.workspaceCancel(warning.item?.visible ?? false))
        destination = plan.destination
        leaveApproved = plan.leaveApproved
        if (plan.closeWarning && warning.item?.visible) warning.item.close()
    }
    function prepareLeave(target) {
        const snapshot = snapshotForm()
        const snapshotJson = snapshot ? JSON.stringify(snapshot) : ""
        const plan = JSON.parse(core.workspacePrepare(JSON.stringify(_state(snapshot)), target ?? "", snapshotJson))
        if (plan.leaveApproved !== undefined) leaveApproved = plan.leaveApproved
        if (plan.destination !== undefined) destination = plan.destination
        if (plan.writingKey !== undefined) writingKey = plan.writingKey
        if (plan.writingJson !== undefined) writingJson = plan.writingJson
        if (plan.writing !== undefined) writing = plan.writing
        if (plan.acknowledgements !== undefined) acknowledgements = plan.acknowledgements
        if (plan.suspend) {
            retained = plan.suspend.retained
            suspending = plan.suspend.suspending
            suspendForm(plan.suspend.kind)
        }
        if (plan.command) model.saveWorkspaceDraft(plan.command.key, plan.command.json)
        return plan.returnValue === true
    }
    function clearSaved() {
        const plan = JSON.parse(core.workspaceClear(JSON.stringify(_state(null))))
        if (plan.action !== "enqueue") return
        savedKey = plan.savedKey
        acknowledgements = plan.acknowledgements
        model.saveWorkspaceDraft(plan.command.key, plan.command.json)
    }
    function formClosed() {
        const plan = JSON.parse(core.workspaceFormClosed(JSON.stringify(_state(null))))
        if (plan.suspending !== undefined) suspending = plan.suspending
        if (plan.destination !== undefined) destination = plan.destination
        if (plan.action === "clear") {
            savedKey = plan.savedKey
            acknowledgements = plan.acknowledgements
            model.saveWorkspaceDraft(plan.command.key, plan.command.json)
        }
    }
    function writeFinished(ok, clearing) {
        const snapshot = snapshotForm()
        const snapshotJson = snapshot ? JSON.stringify(snapshot) : ""
        const plan = JSON.parse(core.workspaceWriteFinished(JSON.stringify(_state(snapshot)), snapshotJson,
            ok === true, clearing === true))
        if (plan.action === "none") return
        if (plan.acknowledgements !== undefined) acknowledgements = plan.acknowledgements
        if (plan.fields) {
            if (plan.fields.writing !== undefined) writing = plan.fields.writing
            if (plan.fields.savedKey !== undefined) savedKey = plan.fields.savedKey
            if (plan.fields.failedWrite !== undefined) failedWrite = plan.fields.failedWrite
            if (plan.fields.destination !== undefined) destination = plan.fields.destination
            if (plan.fields.writingKey !== undefined) writingKey = plan.fields.writingKey
            if (plan.fields.writingJson !== undefined) writingJson = plan.fields.writingJson
        }
        if (plan.command) model.saveWorkspaceDraft(plan.command.key, plan.command.json)
        if (plan.openWarning) {
            warning.active = true
            warning.item.open()
        }
        if (plan.suspend) {
            retained = plan.suspend.retained
            suspending = plan.suspend.suspending
            suspendForm(plan.suspend.kind)
        }
        if (plan.leaveReady !== undefined && plan.leaveReady !== null) {
            destination = ""
            leaveApproved = true
            leaveReady(plan.leaveReady)
            leaveApproved = false
        }
    }
    function eventFinished(requestId,error,uncertain) {
        const plan = JSON.parse(core.workspaceEventFinished(JSON.stringify(_state(null)),
            requestId ?? "", error ?? "", uncertain === true))
        if (plan.action === "none") return
        if (plan.hasRetained) retained = plan.retained
        if (plan.savedKey !== undefined) savedKey = plan.savedKey
        if (plan.acknowledgements !== undefined) acknowledgements = plan.acknowledgements
        if (plan.command) model.saveWorkspaceDraft(plan.command.key, plan.command.json)
    }
    Connections {
        target: drafts.model
        ignoreUnknownSignals: true
        function onWorkspaceDraftSaved(ok, clearing) { drafts.writeFinished(ok, clearing) }
        function onWorkspaceDraftRead(json, ok) {
            const plan = JSON.parse(core.workspaceReadResult(JSON.stringify(drafts._state()), json ?? "", ok !== false))
            drafts.reading = plan.reading
            drafts.readFailed = plan.readFailed
            if (plan.hasSavedKey) drafts.savedKey = plan.savedKey
            if (plan.hasRetained) drafts.retained = plan.retained
        }
    }
    Loader {
        id: warning
        active: false
        sourceComponent: Dialog {
            title: qsTr("Mailbox could not keep your event draft")
            body: qsTr("Your edits are still here. Retry to save them before leaving Calendar.")
            cancelText: qsTr("Keep editing")
            confirmText: qsTr("Retry and switch")
            onRejected: drafts.cancelLeave()
            onAccepted: if (drafts.destination) drafts.prepareLeave(drafts.destination)
        }
    }
}
