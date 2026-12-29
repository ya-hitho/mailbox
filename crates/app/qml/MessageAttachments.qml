import QtCore
import QtQuick
import QtQuick.Dialogs
import Mailbox
import Mailbox.Ui

// The attachments of a MessageStack: the file state, fetch, open, save and copy, the previewer,
// the file menu and the dialogs. MessageStack makes one and keeps its inputs.
// The file state rules and decision plans live in Mailbox's MessageAttachmentsCore
// (`crates/app-core/src/message_attachments.rs`). This item keeps the QML objects, timers,
// focus calls, localized text, dialogs and AttachmentFiles invocations.
QtObject {
    id: root

    property MessageAttachmentsCore core: MessageAttachmentsCore { id: core }

    // The stack: the popups' parent, and its reader helpers and signals.
    required property Item stack
    required property var messages
    required property bool offline

    // Open and save state per attachment ("<message>/<part>"): { phase, op, file, since }. A fetch
    // is "waiting" for delay-spinner, then "downloading", so a fast one never flickers.
    property var files: ({})
    // Per file ("<message>/<part>"): { source, thumbnail, info } once it is on this computer (the
    // attachment cache keeps it across runs), and the person's transfer: { phase: waiting
    // | downloading | saved | failed | rest, op: fetch | open | save, since, reason, retryAt,
    // savedFile, saving, received, total, byPreview }. A transfer is "waiting" for delay-spinner,
    // then "downloading", so a fast one never flickers.
    function fileKey(message, part) { return core.fileKey(message, String(part)) }
    // The files of message `id`: a message of the thread, or the copy of your own on its way.
    function filesOf(id) { return stack.messageOf(id)?.attachments ?? [] }
    function fileState(message, part) {
        return JSON.parse(core.fileState(JSON.stringify(files), message, String(part)))
    }
    function patchFile(message, part, change) {
        files = JSON.parse(core.patchFile(JSON.stringify(files), message, String(part), JSON.stringify(change ?? {})))
    }
    function inFlight(state) { return core.inFlight(JSON.stringify(state ?? {})) }
    // Over 25 MB, a preview asks first (S7, C11).
    readonly property real previewLimit: core.previewLimit()
    function kindOf(file) { return core.kindOf(String(file?.name ?? ""), String(file?.mime_type ?? "")) }
    // The private copy, from the server when it is not here yet.
    function fetchFile(message, file, op) {
        const plan = JSON.parse(core.fetchPlan(JSON.stringify(files), message, JSON.stringify(file),
            String(op), offline, Date.now()))
        if (plan.changed) files = plan.files
        if (plan.call) attachmentFiles.fetch(message, String(file.part), String(file.name ?? ""), String(file.mime_type ?? ""))
    }
    // The files of each Message shown that are on this computer already, with their thumbnails
    // (after a restart, or downloaded in the background), once per Message.
    property var looked: ({})
    function lookupFiles() {
        const plan = JSON.parse(core.lookupPlan(JSON.stringify(messages), JSON.stringify(looked)))
        if (plan.calls.length > 0) looked = plan.looked
        for (const call of plan.calls)
            attachmentFiles.lookup(call.message, JSON.stringify(call.files))
    }
    function lookupMessage(m) {
        const plan = JSON.parse(core.lookupPlan(JSON.stringify([m]), JSON.stringify(looked)))
        if (plan.calls.length > 0) looked = plan.looked
        for (const call of plan.calls)
            attachmentFiles.lookup(call.message, JSON.stringify(call.files))
    }
    // "1.2 MB of 4.0 MB" and 0 … 1, while the size is known.
    function progressOf(state) { return core.progressOf(JSON.stringify(state ?? {})) }
    function openFile(message, file, ask = false) {
        const plan = JSON.parse(core.openPlan(JSON.stringify(files), message, JSON.stringify(file),
            ask === true, Date.now()))
        if (plan.changed) files = plan.files
        if (plan.call) attachmentFiles.open(message, String(file.part), String(file.name ?? ""))
    }
    function saveFile(message, file) {
        const plan = JSON.parse(core.saveDialogPlan(message, JSON.stringify(file), String(saveDialog.currentFolder ?? "")))
        saveDialog.localSource = ""
        saveDialog.message = plan.message
        saveDialog.part = plan.part
        saveDialog.name = plan.name
        saveDialog.selectedFile = plan.selectedFile
        saveDialog.open()
    }
    function save(message, part, name, target) {
        const plan = JSON.parse(core.savePlan(JSON.stringify(files), message, String(part),
            String(target ?? ""), Date.now()))
        if (plan.changed) files = plan.files
        if (plan.call) attachmentFiles.save(message, String(part), String(name ?? ""), target)
    }
    // Copy: the file on the clipboard (a file that is not here downloads first).
    function copyFile(message, file) {
        const plan = JSON.parse(core.copyPlan(JSON.stringify(files), message, JSON.stringify(file),
            offline, Date.now()))
        if (plan.changed) files = plan.files
        if (plan.action === "copy") {
            attachmentFiles.copyFile(plan.source, plan.image)
            fileToast({ message: qsTr("Copied %1").arg(file.name) })
        } else if (plan.action === "fetch") {
            attachmentFiles.fetch(message, String(file.part), String(file.name ?? ""), String(file.mime_type ?? ""))
        }
    }
    function saveAll(message) {
        folderDialog.message = message
        folderDialog.open()
    }
    function saveAllTo(message, folder) {
        attachmentFiles.saveAll(message, core.saveAllList(JSON.stringify(filesOf(message))), folder)
    }
    function retry(message, file) {
        const plan = JSON.parse(core.retryPlan(JSON.stringify(files), message, JSON.stringify(file)))
        if (plan.kind === "save") save(message, file.part, file.name, plan.target)
        else if (plan.kind === "open") openFile(message, file)
        else fetchFile(message, file, "fetch")
    }
    // The folder of a file URL, for "Show in folder".
    function folderOf(file) { return core.folderOf(String(file)) }
    function showInFolder(message, part) {
        const file = core.savedFile(JSON.stringify(files), message, String(part))
        if (file) root.stack.folderRequested(file)
    }
    // A toast in the previewer when it is open, else over the reader.
    function fileToast(options, action) {
        if (core.fileToastTarget(previewer.visible) === "previewer")
            previewer.showToast(options.message, options.action, options.tone, action)
        else root.stack.toast(options, action)
    }

    // What a tile shows for one file.
    function tileOf(message, file) {
        const plan = JSON.parse(core.tileOf(JSON.stringify(files), message, JSON.stringify(file),
            offline, fileMenu.visible, fileMenu.message, fileMenu.part))
        return Object.assign({ name: file.name, size: Format.size(file.size) }, plan)
    }

    // The previewer on file `index` of `message` (the eye, Space, or "Preview" in the menu).
    property real previewMessage: -1
    property int previewIndex: -1
    readonly property var previewFiles: previewMessage >= 0 ? filesOf(previewMessage) : []
    readonly property var previewFile: previewFiles[previewIndex] ?? null
    function previewTile(message, index) {
        return stack.cardOf(message)?.attachmentTile(index) ?? null
    }
    function preview(message, index) {
        previewMessage = message
        showPreviewFile(index)
        previewer.origin = previewTile(message, index)
        previewer.open()
    }
    function showPreviewFile(index) {
        previewIndex = index
        const file = previewFile
        if (!file) return
        const plan = JSON.parse(core.showPreviewPlan(JSON.stringify(files), previewMessage,
            JSON.stringify(file), offline, Date.now()))
        if (plan.changed) files = plan.files
        if (plan.call) attachmentFiles.fetch(previewMessage, String(file.part), String(file.name ?? ""), String(file.mime_type ?? ""))
    }
    // The previewer closed: its downloads that nothing else asked for stop.
    function cancelPreviewDownloads(message) {
        const plan = JSON.parse(core.cancelPreviewPlan(JSON.stringify(files),
            JSON.stringify(filesOf(message)), message))
        for (const part of plan.calls) attachmentFiles.cancel(message, String(part))
        if (plan.changed) files = plan.files
    }
    // The previewer's state for the file shown (attachments.md S1–S12).
    function previewPhase(file, state) {
        return core.previewPhase(JSON.stringify(file), JSON.stringify(state), offline, previewLimit)
    }
    // For MessageStack.
    readonly property alias previewer: previewer
    readonly property alias saveDialog: saveDialog
    readonly property alias fileMenu: fileMenu
    readonly property alias folderDialog: folderDialog

    property list<QtObject> parts: [
        // Saved badges go after duration-toast-life; waiting transfers become "downloading".
        Timer {
            interval: 50
            repeat: true
            running: core.hasPending(JSON.stringify(root.files))
            onTriggered: {
                root.files = JSON.parse(core.tickFiles(JSON.stringify(root.files), Date.now(),
                    Theme.timing.delaySpinner, Theme.timing.durationToastLife))
            }
        },
        AttachmentPreview {
            id: previewer
            readonly property var state: root.previewFile ? root.fileState(root.previewMessage, root.previewFile.part) : ({})
            readonly property var fields: JSON.parse(core.previewFields(JSON.stringify(root.files), root.previewMessage,
                root.previewFile ? JSON.stringify(root.previewFile) : "null", root.offline, root.previewLimit))
            files: root.previewFiles.map(f => ({ name: f.name, size: Format.size(f.size) }))
            index: Math.max(0, root.previewIndex)
            kind: fields.kind
            phase: fields.phase
            source: fields.source
            progress: fields.progress
            progressText: state.total > 0 ? qsTr("%1 of %2").arg(Format.size(state.received)).arg(Format.size(state.total)) : ""
            format: fields.format
            animated: fields.animated
            runsCode: fields.runsCode
            savePending: fields.savePending
            saved: fields.saved
            retryAt: fields.retryAt ? new Date(fields.retryAt * 1000).toLocaleTimeString(Format.locale, Locale.ShortFormat) : ""
            onNavigate: i => {
                root.showPreviewFile(i)
                origin = root.previewTile(root.previewMessage, i)
            }
            onClosed: {
                // Focus goes back to the tile of the file now shown, scrolled into view at once.
                const tile = root.previewTile(root.previewMessage, root.previewIndex)
                root.cancelPreviewDownloads(root.previewMessage)
                root.previewMessage = -1
                root.previewIndex = -1
                if (tile) {
                    root.stack.revealItem(tile)
                    tile.forceActiveFocus(Qt.TabFocusReason)
                }
            }
            onSaveRequested: root.saveFile(root.previewMessage, root.previewFile)
            onSaveAllRequested: root.saveAll(root.previewMessage)
            onOpenInAppRequested: root.openFile(root.previewMessage, root.previewFile)
            onOpenWithRequested: root.openFile(root.previewMessage, root.previewFile, true)
            onCopyRequested: root.copyFile(root.previewMessage, root.previewFile)
            onShowInFolderRequested: root.showInFolder(root.previewMessage, root.previewFile.part)
            onDownloadRequested: {
                const file = root.previewFile
                const plan = JSON.parse(core.downloadRequestPlan(JSON.stringify(root.files), root.previewMessage,
                    JSON.stringify(file), Date.now()))
                if (plan.changed) root.files = plan.files
                attachmentFiles.fetch(root.previewMessage, String(file.part), String(file.name ?? ""), String(file.mime_type ?? ""))
            }
            onLinkActivated: link => root.stack.link(link)
            onTextNeeded: source => attachmentFiles.readText(source)
            onMailNeeded: source => attachmentFiles.readMail(source)
            onNestedSaveRequested: (source, name) => {
                const plan = JSON.parse(core.nestedSaveDialogPlan(String(source), String(name),
                    String(saveDialog.currentFolder ?? "")))
                saveDialog.localSource = plan.localSource
                saveDialog.name = plan.name
                saveDialog.selectedFile = plan.selectedFile
                saveDialog.open()
            }
        },
        // S3: the file shown downloads by itself when the network comes back.
        Connections {
            target: root
            function onOfflineChanged() {
                const file = root.previewFile
                const plan = JSON.parse(core.offlineResumePlan(JSON.stringify(root.files), root.previewMessage,
                    file ? JSON.stringify(file) : "null", root.offline, previewer.visible, Date.now(), root.previewLimit))
                if (plan.changed) root.files = plan.files
                if (plan.call && file)
                    attachmentFiles.fetch(root.previewMessage, String(file.part), String(file.name ?? ""), String(file.mime_type ?? ""))
            }
        },
        // S5: a busy server takes the file again at the time it gave.
        Timer {
            readonly property var busy: JSON.parse(core.busyWaitPlan(JSON.stringify(root.files), root.previewMessage,
                root.previewFile ? root.previewFile.part : "", previewer.visible, Date.now()))
            running: busy.running
            interval: busy.interval
            onTriggered: {
                const file = root.previewFile
                const plan = JSON.parse(core.busyRetryPlan(JSON.stringify(root.files), root.previewMessage,
                    file ? JSON.stringify(file) : "null", root.offline, Date.now()))
                if (plan.changed) root.files = plan.files
                if (plan.call && file)
                    attachmentFiles.fetch(root.previewMessage, String(file.part), String(file.name ?? ""), String(file.mime_type ?? ""))
            }
        },
        // The file menu: the tile's "…", a right click, the Menu key (attachments.md "Chips").
        Menu {
            id: fileMenu
            parent: root.stack
            objectName: "attachmentMenu"
            property real message: -1
            property string part
            readonly property var menuPlan: JSON.parse(core.fileMenuPlan(JSON.stringify(root.files), message, part,
                JSON.stringify(root.filesOf(message)), root.offline, visible))
            readonly property var file: menuPlan.file
            readonly property int index: menuPlan.index
            readonly property var tile: file ? Object.assign({ name: file.name, size: Format.size(file.size) }, menuPlan.tile) : ({})
            readonly property string unavailable: menuPlan.unavailableKind === "offline" ? qsTr("Connect to the internet to download this file.")
                : menuPlan.unavailableKind === "gone" ? qsTr("This file is no longer on the server.") : ""
            readonly property bool textFile: menuPlan.textFile
            function show(message, index, anchor, x, y, keyboard) {
                fileMenu.message = message
                fileMenu.part = core.attachmentPartAt(JSON.stringify(root.filesOf(message)), index)
                if (keyboard) popupFromKeyboard(anchor)
                else popup(anchor, x, y)
            }
            MenuItem {
                visible: fileMenu.menuPlan.previewVisible
                height: visible ? implicitHeight : 0
                text: qsTr("Preview")
                icon.name: "eye"
                kbd: "Space"
                enabled: fileMenu.unavailable === ""
                reason: fileMenu.unavailable
                onTriggered: root.preview(fileMenu.message, fileMenu.index)
            }
            MenuItem {
                visible: fileMenu.menuPlan.openVisible
                height: visible ? implicitHeight : 0
                text: qsTr("Open in app")
                icon.name: "external"
                kbd: Keymap.hint("attachment.openInApp")
                enabled: fileMenu.unavailable === ""
                reason: fileMenu.unavailable
                onTriggered: root.openFile(fileMenu.message, fileMenu.file)
            }
            MenuItem {
                visible: fileMenu.menuPlan.openVisible
                height: visible ? implicitHeight : 0
                text: qsTr("Open with…")
                icon.name: "external"
                enabled: fileMenu.unavailable === ""
                reason: fileMenu.unavailable
                onTriggered: root.openFile(fileMenu.message, fileMenu.file, true)
            }
            MenuSeparator {}
            MenuItem {
                text: qsTr("Save")
                icon.name: "download"
                kbd: Keymap.hint("attachment.save")
                enabled: fileMenu.unavailable === ""
                reason: fileMenu.unavailable
                onTriggered: root.saveFile(fileMenu.message, fileMenu.file)
            }
            MenuItem {
                text: qsTr("Copy")
                icon.name: "copy"
                kbd: Keymap.hint("attachment.copy")
                enabled: fileMenu.unavailable === ""
                reason: fileMenu.unavailable
                onTriggered: root.copyFile(fileMenu.message, fileMenu.file)
            }
            MenuItem {
                visible: fileMenu.menuPlan.saveAllVisible
                height: visible ? implicitHeight : 0
                text: qsTr("Save all")
                icon.name: "download"
                onTriggered: root.saveAll(fileMenu.message)
            }
            MenuItem {
                visible: fileMenu.menuPlan.showInFolder
                height: visible ? implicitHeight : 0
                text: qsTr("Show in folder")
                icon.name: "folder"
                onTriggered: root.showInFolder(fileMenu.message, fileMenu.part)
            }
        },
        AttachmentFiles {
            id: attachmentFiles
            onProgress: (message, part, received, total) => {
                const plan = JSON.parse(core.progressPlan(JSON.stringify(root.files), message, part, received, total))
                if (plan.apply) root.files = plan.files
            }
            onCached: (message, part, file, thumbnail) =>
                root.patchFile(message, part, { source: String(file), thumbnail: String(thumbnail) })
            onFetched: (message, part, file, info) => {
                const plan = JSON.parse(core.fetchedPlan(JSON.stringify(root.files), message, part, String(file),
                    info, JSON.stringify(root.filesOf(message))))
                root.files = plan.files
                if (plan.copyFile) root.copyFile(message, plan.copyFile)
            }
            onOpened: (message, part, file) => {
                const plan = JSON.parse(core.openedPlan(JSON.stringify(root.files), message, part, String(file),
                    JSON.stringify(root.filesOf(message))))
                root.files = plan.files
                root.stack.launchRequested(file, plan.ask)
                if (plan.fetch)
                    attachmentFiles.fetch(message, String(part), String(plan.name), String(plan.mime))
            }
            onSaved: (message, part, file) => {
                const plan = JSON.parse(core.savedPlan(JSON.stringify(root.files), message, part, String(file),
                    Date.now(), JSON.stringify(root.filesOf(message))))
                if (plan.changed) root.files = plan.files
                if (plan.kind === "local") {
                    root.fileToast({ message: qsTr("Saved %1").arg(part), action: qsTr("Show in folder") },
                        () => root.stack.folderRequested(file))
                    return
                }
                if (plan.kind !== "saved") return
                if (plan.fetch)
                    attachmentFiles.fetch(message, String(part), String(plan.name), String(plan.mime))
                root.fileToast({ message: qsTr("Saved %1").arg(plan.name), action: qsTr("Show in folder") },
                    () => root.stack.folderRequested(file))
            }
            onSavedAll: (message, count, missing, folder) => {
                const text = core.savedAllKind(missing) === "partial"
                    ? qsTr("Saved %1 files. %2 files are not on this computer yet.").arg(count).arg(missing)
                    : qsTr("Saved %1 files").arg(count)
                root.fileToast({ message: text, action: qsTr("Show in folder") }, () => root.stack.openUrl(folder))
            }
            onTextRead: (file, text, cut) => previewer.texts = root.stack.copyWith(previewer.texts, previewer.urlKey(file), { text: text, cut: cut })
            onMailRead: (file, mail) => previewer.mails = root.stack.copyWith(previewer.mails, previewer.urlKey(file), mail !== "" ? JSON.parse(mail) : null)
            onFailed: (message, part, reason, error, retryAt) => {
                const plan = JSON.parse(core.failedPlan(JSON.stringify(root.files), message, part, reason, retryAt))
                if (plan.changed) root.files = plan.files
                if (plan.kind === "local" || plan.kind === "write")
                    root.fileToast({ message: error, tone: "error" })
            }
        },
        FileDialog {
            id: saveDialog
            property real message
            property string part
            property string name
            // A file of an attached message: already here, saved by a copy.
            property url localSource
            fileMode: FileDialog.SaveFile
            currentFolder: StandardPaths.writableLocation(StandardPaths.DownloadLocation)
            onAccepted: {
                if (core.saveDialogAccept(String(localSource)) === "local")
                    attachmentFiles.saveLocal(localSource, name, selectedFile)
                else root.save(message, part, name, selectedFile)
            }
            onVisibleChanged: if (!visible) Qt.callLater(previewer.focusStage)
        },
        FolderDialog {
            id: folderDialog
            property real message
            currentFolder: StandardPaths.writableLocation(StandardPaths.DownloadLocation)
            onAccepted: root.saveAllTo(message, selectedFolder)
            onVisibleChanged: if (!visible) Qt.callLater(previewer.focusStage)
        }
    ]
}
