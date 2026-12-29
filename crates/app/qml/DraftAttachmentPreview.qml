import QtCore
import QtQuick
import QtQuick.Dialogs
import Mailbox
import Mailbox.Ui

// The same popup that MessageStack uses. The draft stores bytes, so an action first
// asks its composer for a private local copy. No file content passes through QML.
AttachmentPreview {
    id: root

    // Selection, cache and save/open decisions live in Mailbox's ReaderWindowsCore.
    ReaderWindowsCore { id: winCore }

    property var attachments: []
    property var chipAt: null
    property var inspection: null
    property url localSource
    property int revision: 0
    property var pending: ({})
    property var localCopies: ({})
    property var savedFiles: ({})
    property var launchHandler: (file, ask) => desktop.launch(file, ask)
    signal launchRequested(url file, bool ask)
    onLaunchRequested: (file, ask) => launchHandler(file, ask)
    signal notification(string message, bool error)

    readonly property var current: attachments[index] ?? null
    files: attachments.map(f => ({name: f.name, size: Format.size(f.size)}))
    kind: winCore.draftKind(JSON.stringify(current ?? null), JSON.stringify(inspection ?? null))
    phase: inspection ? winCore.localPhase(JSON.stringify(inspection)) : "loading"
    source: inspection ? localSource : ""
    format: winCore.draftFormat(JSON.stringify(current ?? null), JSON.stringify(inspection ?? null))
    animated: winCore.draftAnimated(format)
    runsCode: winCore.draftRunsCode(JSON.stringify(current ?? null))
    saved: winCore.draftSaved(JSON.stringify(current ?? null), JSON.stringify(savedFiles ?? {}))

    function mime(f) { return winCore.attachmentMime(JSON.stringify(f ?? null)) }
    // The downloaded copy of a forwarded file, by key, while its draft copy is asked for.
    property var downloaded: ({})
    function key(f) { return winCore.draftKey(JSON.stringify(f ?? null)) }
    function warn(error) {
        if (visible) showToast(error, "", "error")
        else notification(error, true)
    }
    function note(message, action, run) {
        if (visible) showToast(message, action, "", run)
        else notification(message, false)
    }
    function localFile(f) {
        return new Promise((resolve, reject) => {
            if (!winCore.draftFileReady(JSON.stringify(f ?? null))) {
                reject(qsTr("Could not read this attachment."))
                return
            }
            const k = key(f)
            const plan = JSON.parse(winCore.draftLocalPlan(JSON.stringify(f), !!localCopies[k], !!pending[k]))
            if (plan.kind === "cache") {
                resolve(localCopies[k])
                return
            }
            if (plan.kind === "pending") {
                pending[k].push({resolve, reject})
                return
            }
            if (plan.kind !== "prepare") {
                reject(qsTr("Could not read this attachment."))
                return
            }
            pending[k] = [{resolve, reject}]
            downloaded[k] = plan.downloaded
            Composer.prepareDraftFile(f.draftId, f.fileId, f.name)
        })
    }
    Connections {
        target: Composer
        function onDraftFilePrepared(draftId, fileId, path, error) {
            const k = winCore.draftKey(JSON.stringify({draftId: draftId, fileId: fileId}))
            const calls = root.pending[k] ?? []
            // A forwarded file before the first draft save: the original's downloaded copy.
            const plan = JSON.parse(winCore.preparedPlan(String(root.downloaded[k] ?? ""),
                String(error ?? ""), String(path ?? ""), calls.length))
            delete root.pending[k]
            delete root.downloaded[k]
            if (plan.kind === "ignore") return
            let localPath = plan.path
            if (plan.useCopy) localPath = Format.filePath(plan.copy)
            if (plan.kind === "store") root.localCopies[k] = {path: localPath, url: desktop.localUrl(localPath)}
            for (const call of calls) {
                if (plan.kind === "store") call.resolve(root.localCopies[k])
                else call.reject(plan.error || qsTr("Could not read this attachment."))
            }
        }
    }
    function showFiles(items, at, focusItem) {
        if (at === undefined || at === null || !winCore.draftShowAllowed(JSON.stringify(items ?? []), at)) return
        attachments = items
        chipAt = focusItem
        selectFile(at)
        open()
    }
    function selectFile(at) {
        const request = ++revision
        inspection = null
        localSource = ""
        index = at
        origin = chipAt ? chipAt(at) : null
        const f = current
        localFile(f).then(local => {
            if (request !== revision) return
            localSource = local.url
            desktop.inspectLocal(local.url, f.name, mime(f))
        }, error => {
            if (request !== revision) return
            inspection = {damaged: true}
            warn(error)
        })
    }
    function openFile(f, ask = false) {
        const plan = JSON.parse(winCore.draftOpenPlan(JSON.stringify(f ?? null), !!ask))
        if (plan.kind !== "launch") return
        localFile(f).then(local => launchRequested(local.url, plan.ask), warn)
    }
    function copyFile(f) {
        localFile(f).then(local => {
            desktop.copyFile(local.url, winCore.draftCopyImage(JSON.stringify(f ?? null)))
            note(qsTr("Copied %1").arg(f.name))
        }, warn)
    }
    function saveFile(f) {
        localFile(f).then(local => saveAs(local.url, f.name, key(f)), warn)
    }
    function saveAs(url, name, k) {
        const plan = JSON.parse(winCore.saveDialogPlan(String(url ?? ""), String(name ?? ""), String(k ?? ""),
            String(targetFile.currentFolder ?? "")))
        targetFile.source = plan.source
        targetFile.name = plan.name
        targetFile.fileKey = plan.fileKey
        targetFile.selectedFile = plan.selectedFile
        targetFile.open()
    }
    function saveAllTo(folder) {
        const copies = attachments.map(f => localFile(f).then(local => ({local_path: local.path, name: f.name})))
        Promise.all(copies).then(items => desktop.saveLocalFiles(JSON.stringify(items), folder), warn)
    }

    onNavigate: at => selectFile(at)
    onClosed: {
        const chip = chipAt ? chipAt(index) : null
        ++revision
        attachments = []
        localCopies = ({})
        chipAt = null
        origin = null
        localSource = ""
        inspection = null
        texts = ({})
        mails = ({})
        if (chip) chip.forceActiveFocus(Qt.TabFocusReason)
    }
    onOpenInAppRequested: openFile(current)
    onOpenWithRequested: openFile(current, true)
    onCopyRequested: copyFile(current)
    onSaveRequested: saveFile(current)
    onSaveAllRequested: targetFolder.open()
    onShowInFolderRequested: if (saved) desktop.showInFolder(savedFiles[key(current)])
    onDownloadRequested: if (current) selectFile(index)
    onNestedSaveRequested: (url, name) => saveAs(url, name, "")
    onTextNeeded: url => desktop.readText(url)
    onMailNeeded: url => desktop.readMail(url)
    onLinkActivated: url => {
        if (winCore.externalLinkAllowed(String(url ?? ""))) Qt.openUrlExternally(url)
    }

    AttachmentFiles {
        id: desktop
        onLocalInspected: (url, json) => {
            if (root.urlKey(root.localSource) === root.urlKey(url)) root.inspection = json ? JSON.parse(json) : {damaged: true}
        }
        onTextRead: (url, text, cut) => {
            if (root.visible) root.texts = Object.assign({}, root.texts, {[root.urlKey(url)]: {text, cut}})
        }
        onMailRead: (url, json) => {
            if (root.visible) root.mails = Object.assign({}, root.mails, {[root.urlKey(url)]: json ? JSON.parse(json) : null})
        }
        onSaved: (message, name, file) => {
            const k = targetFile.writes[String(file)]
            if (k) root.savedFiles = Object.assign({}, root.savedFiles, {[k]: file})
            delete targetFile.writes[String(file)]
            root.note(qsTr("Saved %1").arg(name), qsTr("Show in folder"), () => desktop.showInFolder(file))
        }
        onSavedAll: (message, count, missing, folder) => root.note(qsTr("Saved %1 files").arg(count), qsTr("Show in folder"), () => Qt.openUrlExternally(folder))
        onFailed: (message, part, reason, error) => root.warn(error)
        onLaunchFailed: (file, folder) => Qt.openUrlExternally(folder ? String(file).replace(/\/[^/]*$/, "") : file)
    }
    FileDialog {
        id: targetFile
        property url source
        property string name
        property string fileKey
        property var writes: ({})
        fileMode: FileDialog.SaveFile
        currentFolder: StandardPaths.writableLocation(StandardPaths.DownloadLocation)
        onAccepted: {
            writes[String(selectedFile)] = fileKey
            desktop.saveLocal(source, name, selectedFile)
        }
        onVisibleChanged: if (!visible) Qt.callLater(root.focusStage)
    }
    FolderDialog {
        id: targetFolder
        currentFolder: StandardPaths.writableLocation(StandardPaths.DownloadLocation)
        onAccepted: root.saveAllTo(selectedFolder)
        onVisibleChanged: if (!visible) Qt.callLater(root.focusStage)
    }
}
