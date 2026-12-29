import QtCore
import QtQuick
import QtQuick.Dialogs
import Mailbox
import Mailbox.Ui

// Thread actions address the row that opened the menu. Reading its metadata never opens it
// in the reader. Message actions keep their own message ID, including on collapsed cards.
Item {
    id: actions
    required property var shell
    required property var stack
    // The actions of a thread's own window (ReaderWindow): no list there to select in, and no
    // second window.
    property bool windowed: false
    readonly property bool inDrafts: !windowed && shell.draftsView
    // Archive, Delete, a move or a spam mark took these threads from where they were.
    signal moved(var ids)
    readonly property alias menu: menu
    readonly property alias picker: picker
    readonly property alias pdfDialog: pdfDialog
    readonly property bool menusOpen: menu.visible || picker.visible
    readonly property real outlinedThread: menu.visible && !messageTarget && !fromBar ? menuThread : -1
    // The checked threads, in check order (ThreadListModel selection).
    readonly property var selected: shell.selection.ids ?? []
    // The open menu is the selection menu of the ActionBar's More button.
    property bool fromBar: false
    // The open menu and its action are for one thread, whatever is checked (the reader's toolbar).
    property bool alone: false
    property string menuVia: "context_menu"
    property var current: null
    property var paletteItems: []
    property var pending: null
    property var targets: []
    property var messageTarget: null
    // A right-click in a mail page: its selection, its link and selectAll() (HtmlBody).
    property var pageTarget: null
    property real messageThread: -1
    property real menuThread: -1

    // A command that runs whichever of its two actions the threads offer (the keys and the swipes).
    readonly property var eitherOf: ({ archiveKey: ["archive", "inbox"], starKey: ["star", "unstar"], readKey: ["read", "unread"] })

    // The action matrix, target resolution, pending thread-menu state and run plans live in
    // Mailbox's ReaderActionsCore (`crates/app-core/src/reader_actions.rs`). QML keeps the
    // localized words, key hints, menu/popup objects, geometry, focus and imperative calls.
    ReaderActionsCore { id: coreObject }

    function action(id, label, icon, kbd = "", reason = "", danger = false) {
        return {id, label, icon, kbd, reason, danger}
    }
    function labelOf(entry) {
        switch (entry.labelKey) {
        case "reply": return qsTr("Reply")
        case "replyAll": return qsTr("Reply all")
        case "replyList": return qsTr("Reply to list")
        case "forward": return qsTr("Forward")
        case "forwardAttached": return qsTr("Forward as attachment")
        case "fromSender": return qsTr("All mail from %1").arg(entry.labelArg)
        case "openWindow": return qsTr("Open in new window")
        case "archive": return qsTr("Archive")
        case "inbox": return qsTr("Move to Inbox")
        case "move": return qsTr("Move to folder")
        case "unstar": return qsTr("Unstar")
        case "star": return qsTr("Star")
        case "read": return qsTr("Mark as read")
        case "unread": return qsTr("Mark as unread")
        case "selectUnread": return qsTr("Select unread")
        case "clear": return qsTr("Clear selection")
        case "delete": return qsTr("Delete")
        case "select": return qsTr("Select")
        case "savePdf": return qsTr("Save as PDF")
        case "notSpam": return qsTr("Not spam")
        case "spam": return qsTr("Mark as spam")
        case "discardDraft": return qsTr("Discard draft")
        case "copy": return qsTr("Copy")
        case "copyLink": return qsTr("Copy link address")
        case "selectAll": return qsTr("Select all")
        case "unreadFrom": return qsTr("Mark as unread from here")
        case "detailsHide": return qsTr("Hide details")
        case "detailsShow": return qsTr("Show details")
        case "mailColorsShowAsSent": return qsTr("Show as sent")
        case "mailColorsMatchTheme": return qsTr("Match theme")
        case "viewOriginal": return qsTr("View original")
        case "copyId": return qsTr("Copy message ID")
        }
        return ""
    }
    function reasonText(key) {
        switch (key) {
        case "archiveGone": return qsTr("The archive folder you chose is not on the server. Choose another in Settings › Accounts.")
        case "noArchive": return qsTr("This account has no Archive folder. Choose one in Settings › Accounts.")
        case "noInbox": return qsTr("This account has no Inbox folder.")
        case "moveCrossAccount": return qsTr("Pick threads from one account to move them.")
        case "noSpam": return qsTr("This account has no Spam folder.")
        case "forwardAttachedOffline": return qsTr("Connect to the internet to forward this message as an attachment.")
        case "forwardBlocked": return qsTr("Connect to the internet to forward this message.")
        }
        return ""
    }
    function localizeEntry(entry) {
        if (entry.kind === "separator") return { separator: true }
        if (entry.kind === "heading")
            return { title: entry.titleKey === "selectedCount" ? qsTr("%n selected", "", entry.count) : "" }
        return { id: entry.id, label: labelOf(entry), icon: entry.icon,
                 kbd: entry.kbdKey ? Keymap.hint(entry.kbdKey) : (entry.kbd ?? ""),
                 reason: entry.reasonKey ? reasonText(entry.reasonKey) : (entry.reason ?? ""),
                 danger: !!entry.danger }
    }
    function localizeItems(items) {
        return items.map(localizeEntry)
    }
    // `forwardReason`: why Forward is disabled ("" when it works). R is the default reply
    // (Settings › Compose), Shift R the other one; `list`: the message came through a mailing
    // list. Forward as attachment sends the message as the server has it, so it needs the network.
    function replies(all, forwardReason = "", list = false) {
        return localizeItems(JSON.parse(coreObject.replies(all, forwardReason ?? "", list,
            !!shell.compose?.defaultReplyAll, !!shell.compose?.offline)))
    }
    function fromSender(name, address) {
        return localizeEntry(JSON.parse(coreObject.fromSender(String(name ?? ""), String(address ?? ""))))
    }
    function openWindow() { return localizeEntry(JSON.parse(coreObject.openWindow())) }
    // Why Archive is off: the folder the person chose left the server, or the account has none.
    // Both point to the choice in Settings › Accounts.
    function archiveReason(rows) {
        return reasonText(coreObject.archiveReason(JSON.stringify(rows)))
    }
    function threadItems(rows, alone = false) {
        return localizeItems(JSON.parse(coreObject.threadItems(JSON.stringify(rows), alone,
            JSON.stringify(selected), windowed, inDrafts, !!shell.canSelectUnread,
            inDrafts ? !!shell.threadHasDraft : false,
            !!shell.compose?.defaultReplyAll, !!shell.compose?.offline)))
    }
    // The page's part of a right-click in a mail: Copy for a selection, Copy link address on a
    // link, Select all; then the message's actions.
    function pageItems(page) {
        if (!page) return []
        return localizeItems(JSON.parse(coreObject.pageItems(true, !!page.text, !!page.link)))
    }
    function messageItems(m) {
        const hasColors = !!(m.html && !m.plain && stack.reader?.hasDesign(m.id))
        const summary = {
            id: m.id, can_reply_all: !!m.can_reply_all, can_reply_list: !!m.can_reply_list,
            sender: { name: m.sender?.name ?? "", email: m.sender?.email ?? "" },
            html: !!m.html, plain: !!m.plain, message_id: m.message_id ?? ""
        }
        return localizeItems(JSON.parse(coreObject.messageItems(JSON.stringify(summary),
            stack.forwardBlocked ? stack.forwardBlocked(m.id) !== "" : false,
            !!shell.compose?.defaultReplyAll, !!shell.compose?.offline,
            stack.detailsVisible ? !!stack.detailsVisible(m.id) : false, hasColors,
            hasColors ? !!stack.themedFor(m.id) : false)))
    }
    // Save as PDF: the thread, or one of its messages, with the reader's look and image rule.
    function savePdf(thread, message, subject) {
        const requestJson = coreObject.pdfRequest(thread, message, !!stack.reader,
            stack.look ?? "", Theme.text.body.font.family, Theme.text.body.font.pixelSize,
            !!stack.blockRemoteImages, JSON.stringify(stack.imagesFrom ?? []),
            JSON.stringify(stack.loadOnce ?? {}))
        if (requestJson === "") return
        const folder = StandardPaths.writableLocation(StandardPaths.DownloadLocation)
        pdfDialog.request = JSON.parse(requestJson)
        pdfDialog.currentFolder = folder
        pdfDialog.selectedFile = stack.reader.pdfSuggestedFileUrl(folder, subject)
        pdfDialog.open()
    }
    function toggleSelection(id) {
        if (id >= 0) shell.threads.toggleChecked(shell.threads.rowOf(id))
    }
    function refreshCurrent() {
        const plan = JSON.parse(coreObject.refreshCurrentPlan(JSON.stringify(current), shell.currentThread ?? -1))
        if (!plan.keep) current = null
        if (plan.request) MailService.requestThreadMenu(plan.thread)
    }
    function dismiss() {
        pending = null
        menu.close()
        picker.close()
    }
    // `bulk`: act on the selection whatever `id` is (the bar, its keys, the palette).
    // `alone`: act on `id` only, also while it is checked.
    // `via`: the path the person took, for the usage count ("shortcut", "toolbar", "palette", "row_swipe"…).
    function request(id, kind, anchor, x, y, keyboard, command, bulk = false, above = false, via = "shortcut", alone = false) {
        // At once: the answer about the thread could come after another mailbox opened.
        const plan = JSON.parse(coreObject.requestPlan(id, bulk, alone, inDrafts, command ?? "", JSON.stringify(selected)))
        if (plan.kind === "discardDraft") {
            shell.discardDraft(via)
            return
        }
        if (plan.kind !== "request") return
        pending = { id, ids: plan.ids, kind, point: anchor ? anchor.mapToItem(actions, x, y) : Qt.point(0, 0),
                    keyboard, command, above, via, alone, data: {} }
        for (const item of plan.ids) MailService.requestThreadMenu(item)
    }
    function showThread(id, anchor, x, y, keyboard, via = "context_menu") {
        request(id, "menu", anchor, x, y, keyboard, "", false, false, via)
    }
    // The keys and the palette act on the selection, but on the thread itself where it is the page.
    readonly property bool onSelection: coreObject.onSelection(JSON.stringify(selected), !!shell.readerPaged)
    // The thread an action without a target acts on: the last checked one stands for the selection.
    readonly property real target: coreObject.target(JSON.stringify(selected), !!shell.readerPaged, shell.currentThread ?? -1)
    function preparePalette() {
        dismiss()
        paletteItems = []
        request(target, "palette", null, 0, 0, false, "", onSelection, false, "palette", !onSelection)
    }
    function runCurrent(id, via = "shortcut") { request(target, "action", null, 0, 0, false, id, onSelection, false, via, !onSelection) }
    // The reader's toolbar: the thread it shows, never the selection.
    function runOpen(thread, id) { request(thread, "action", null, 0, 0, false, id, false, false, "toolbar", true) }
    function showOpen(thread, button) { request(thread, "menu", button, 0, button.height, false, "", false, false, "toolbar", true) }
    // The ActionBar's More: the selection menu above the bar, at its right edge.
    function showSelection(bar) {
        request(target, "menu", bar, bar.width, 0, false, "", true, true, "selection_bar")
    }
    Connections {
        target: MailService
        function onThreadMenuReady(id, json) {
            const req = actions.pending
            const pendingJson = req ? JSON.stringify({ id: req.id, ids: req.ids, kind: req.kind,
                keyboard: req.keyboard, command: req.command, above: req.above, via: req.via,
                alone: req.alone, data: req.data ?? {} }) : "null"
            const plan = JSON.parse(coreObject.threadMenuReady(pendingJson, id, json,
                actions.shell.currentThread ?? -1, JSON.stringify(actions.selected),
                actions.windowed, actions.inDrafts, !!actions.shell.canSelectUnread,
                actions.inDrafts ? !!actions.shell.threadHasDraft : false,
                !!actions.shell.compose?.defaultReplyAll, !!actions.shell.compose?.offline))
            if (plan.currentUpdate) actions.current = plan.current
            if (plan.pendingAction === "clear") actions.pending = null
            else if (plan.pendingAction === "update" && req)
                actions.pending = Object.assign({}, req, { data: plan.pendingData })
            if (plan.requestKind === "palette") {
                actions.paletteItems = actions.localizeItems(plan.paletteItems)
                return
            }
            if (plan.requestKind === "menu" || plan.requestKind === "command") {
                actions.messageTarget = null
                actions.targets = plan.rows
                actions.alone = plan.alone
                if (plan.requestKind === "menu") {
                    actions.menuThread = req.id
                    actions.fromBar = req.above
                    actions.menuVia = req.via
                    actions.show(actions.localizeItems(plan.items), req.point, req.keyboard, req.above)
                } else {
                    const match = plan.match ? actions.localizeEntry(plan.match) : null
                    if (plan.refuse && match) actions.shell.refuse(match)
                    else if (match) actions.run(match.id, req.via)
                }
            }
        }
    }
    function showMessage(m, anchor, x, y, keyboard, page) {
        pending = null
        fromBar = false
        menuVia = "context_menu"
        messageTarget = m
        pageTarget = page
        messageThread = shell.currentThread
        targets = []
        show(pageItems(page).concat(messageItems(m)), anchor.mapToItem(actions, x, y), keyboard)
    }
    function show(items, point, keyboard, above = false) {
        while (menu.count) menu.removeItem(menu.itemAt(menu.count - 1))
        for (const entry of items) {
            const item = entry.separator ? divider.createObject(menu.contentItem)
                : entry.title ? heading.createObject(menu.contentItem, {text: entry.title})
                : choice.createObject(menu.contentItem, {entry})
            menu.addItem(item)
        }
        menu.popup(actions, point.x, point.y)
        if (above) {
            menu.x = point.x - menu.width
            menu.y = point.y - menu.height - Theme.space2
        }
        if (keyboard && menu.navigable().length) menu.makeCurrent(menu.navigable()[0])
    }
    function sourceFolder(c) {
        return coreObject.sourceFolder(JSON.stringify(c), !!shell.threads?.searching,
            shell.folder ?? "", shell.mailbox ?? "")
    }
    function move(rows, destination) {
        const moves = JSON.parse(coreObject.movePlan(JSON.stringify(rows), destination,
            !!shell.threads?.searching, shell.folder ?? "", shell.mailbox ?? ""))
        for (const step of moves) MailService.moveThread(step.thread, step.destination, step.source)
    }
    // The action is the selection's: its rows leave together.
    function onChecked(rows) { return coreObject.onChecked(JSON.stringify(rows), JSON.stringify(selected), alone) }
    function run(id, via = "context_menu") {
        const m = messageTarget
        const plan = JSON.parse(coreObject.runPlan(JSON.stringify({
            action: id, via: via, currentThread: shell.currentThread ?? -1,
            messageThread: messageThread,
            messageTarget: m ? { id: m.id, senderEmail: m.sender?.email ?? "" } : null,
            targets: targets, selected: selected, alone: alone, inDrafts: inDrafts,
            threadSubject: shell.thread?.subject ?? "",
            searching: !!shell.threads?.searching, folder: shell.folder ?? "", mailbox: shell.mailbox ?? ""
        })))
        if (plan.ignore) return
        // An action uses the thread; a menu that closes with no choice does not.
        if (plan.readerUsed) shell.readerUsed()
        const effect = plan.effect
        switch (effect.kind) {
        case "compose": shell.compose.open(effect.action, effect.message); return
        case "forwardAttached": shell.compose.forwardAsAttachment(effect.message); return
        case "mailColors": stack.toggleMailColors(effect.message); return
        case "details": stack.toggleDetails(effect.message); return
        case "savePdf": savePdf(effect.thread, effect.message, effect.subject); return
        case "viewOriginal": stack.originalRequested(effect.message); return
        case "copyId": stack.copyMessageId(effect.message); return
        case "copyText": stack.copyText(effect.source === "link" ? pageTarget.link : pageTarget.text); return
        case "selectAll": pageTarget.selectAll(); return
        case "unreadFrom": shell.stopAutoRead(effect.thread); MailService.markUnreadFrom(effect.thread, effect.message); return
        case "searchSender": shell.searchSender(effect.address); return
        case "movePicker":
            picker.rows = targets.slice()
            picker.bulk = effect.bulk
            picker.query = ""
            picker.open()
            picker.input.forceActiveFocus()
            return
        case "openWindow": shell.openThreadWindow(effect.thread); return
        case "select": toggleSelection(effect.thread); return
        case "selectUnread": shell.selectUnread(); return
        case "clearSelection": shell.threads.clearChecked(); return
        case "discardDraft": shell.discardDraft(via); return
        case "removeTogether": shell.removeTogether(targets, effect.action); return
        case "batch":
            // On the selection, the rows that leave go together (ActionBar README "Motion").
            for (const step of effect.steps) {
                if (step.kind === "archive") shell.threads.archive(step.thread)
                else if (step.kind === "trash") shell.threads.trash(step.thread)
                else if (step.kind === "move") MailService.moveThread(step.thread, step.destination, step.source)
                else if (step.kind === "star") MailService.setStarred(step.thread, step.starred)
                else if (step.kind === "read") {
                    shell.stopAutoRead(step.thread)
                    MailService.setUnread(step.thread, step.unread)
                }
            }
            if (effect.undo === "unarchive") shell.offerUnarchive(effect.ids)
            else if (effect.undo === "undoTrash") shell.offerUndoTrash(effect.ids)
            if (effect.moved) moved(effect.ids)
            return
        }
    }
    Menu {
        id: menu
        objectName: "readerContextMenu"
    }
    FileDialog {
        id: pdfDialog
        objectName: "pdfDialog"
        property var request: null
        title: qsTr("Save as PDF")
        fileMode: FileDialog.SaveFile
        defaultSuffix: "pdf"
        nameFilters: [qsTr("PDF documents (*.pdf)")]
        onAccepted: {
            if (request && stack.reader) stack.reader.savePdf(JSON.stringify(Object.assign({ file: selectedFile.toString() }, request)))
        }
    }
    Connections {
        target: actions.stack?.reader ?? null
        function onPdfSaved(ok, detail) {
            const kind = coreObject.pdfSavedKind(ok, detail ?? "")
            if (kind === "saved") {
                actions.stack.toast({ message: qsTr("Saved as PDF"), action: qsTr("Show in folder") },
                                    () => actions.stack.folderRequested(detail))
            } else if (kind === "notDownloaded") {
                actions.stack.toast({ message: qsTr("Mailbox has not downloaded every message yet, try again in a moment"), tone: "error" }, null)
            } else {
                actions.stack.toast({ message: qsTr("Mailbox could not save the PDF"), tone: "error" }, null)
            }
        }
    }
    Component { id: divider; MenuSeparator {} }
    Component { id: heading; MenuText {} }
    Component {
        id: choice
        MenuItem {
            required property var entry
            text: entry.label
            icon.name: entry.icon
            kbd: entry.kbd
            reason: entry.reason
            enabled: !reason
            danger: entry.danger
            onTriggered: actions.run(entry.id, actions.menuVia)
        }
    }
    CommandPalette {
        id: picker
        objectName: "movePicker"
        property var rows: []
        property bool bulk: false
        title: qsTr("Move to folder")
        prefix: qsTr("Move to")
        placeholder: qsTr("Folder name")
        groups: {
            return JSON.parse(coreObject.pickerGroups(JSON.stringify(rows), query)).map(group => ({
                title: group.titleKind === "spamTrash" ? qsTr("Spam and Trash") : group.title,
                items: group.items
            }))
        }
        shortcutLink: true
        onShortcutsRequested: { close(); shell.openShortcutSheet("palette") }
        onActivated: item => {
            if (bulk)
                actions.shell.removeTogether(rows, "move", item.folderId, item.label)
            else {
                actions.move(rows, item.folderId)
                actions.moved(rows.map(r => r.id))
            }
        }
    }
}
