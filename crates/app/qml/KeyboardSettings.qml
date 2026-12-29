import QtQuick
import QtQuick.Layouts
import Mailbox.Ui
import Mailbox

// Settings › Keyboard (artboards Settings2Keyboard*): the preset (the set of built-in keys), then
// every action of the keymap in groups, its built-in keys and the person's own. The person adds a
// key with the recorder under a row (Enter on the row, or its +), removes one with its ×, searches
// by name or by pressed keys, removes saved keys that do not work, and resets all. Every remove,
// move, replace, reset and change of preset shows a toast with Undo (one level: KeymapEngine.undo).
// The state and rules live in Mailbox's KeyboardSettingsCore (`crates/app-core/src/keyboard_settings.rs`);
// this keeps the widgets, focus, layout, motion and localized wording.
ColumnLayout {
    id: root

    // The section page: the toast and the dialog sit over it.
    required property Item overlay
    property bool narrow: false

    readonly property alias words: words
    KeyboardWords { id: words }
    // The type of the rows' source words, for the width of their column (one for all).
    readonly property alias captionMetrics: captionMetrics
    FontMetrics { id: captionMetrics; font: Theme.text.caption.font }
    readonly property var problems: Keymap.problems

    // The localized labels and group order the core searches.
    readonly property string wordsJson: {
        const labels = {}
        for (const entry of words.table) labels[entry.action] = entry.label
        return JSON.stringify({ labels: labels, groups: words.groups.map(g => g.actions) })
    }

    property KeyboardSettingsCore coreObject: KeyboardSettingsCore {
        tableJson: KeymapEngine.table
        savedJson: KeymapEngine.saved
        wordsJson: root.wordsJson
        searchText: search.text
        recorderKeysText: searchRecorder.keysText
    }

    // The person's own keys that work, in the order they were added, also one that the preset has
    // built in: the saved form has them first, then the problems.
    readonly property var ownKeys: JSON.parse(coreObject.ownKeysJson)
    readonly property int ownCount: coreObject.ownCount
    readonly property bool wholeProblem: coreObject.wholeProblem

    // The action whose row records a key; "" for none.
    readonly property string recordingAction: coreObject.recordingAction
    // Key search: the field takes pressed keys.
    readonly property bool keySearch: coreObject.keySearch
    readonly property string query: coreObject.query
    readonly property string keyQuery: coreObject.keyQuery
    // A key that a key search found no action for, after "Clear search": the next recorder starts
    // with it ([{ keys, hint }]).
    readonly property var waiting: JSON.parse(coreObject.waitingJson)
    // Esc is the page's: it ends a recording, a key search or a waiting key.
    readonly property bool wantsEsc: coreObject.wantsEsc || resetDialog.visible || presetDialog.visible

    readonly property alias search: search
    readonly property alias searchRecorder: searchRecorder
    readonly property alias toast: toast
    readonly property alias resetDialog: resetDialog
    readonly property alias presetControl: presetControl
    readonly property alias presetDialog: presetDialog
    readonly property alias problemsCard: problemsCard
    // Every row by its action, for the focus moves.
    property var rowFor: ({})
    property var rowOrder: []
    // The Reset all button the last toast's Undo returns to, captured at the act.
    property var resetFocusButton: null
    readonly property var undoFocus: JSON.parse(coreObject.undoFocusJson)
    readonly property var resetState: JSON.parse(coreObject.resetStateJson)
    // The reset dialog's list: each key of one's own, then the keys that do not work.
    readonly property var resetList: JSON.parse(coreObject.resetListJson).map(entry => ({
        presses: entry.presses ?? [],
        text: resetEntryText(entry)
    }))

    spacing: 0

    function resetEntryText(entry) {
        if (entry.kind === "own") return words.label(entry.action)
        if (entry.kind === "unknown_action") return qsTr("An action this version of Mailbox does not have (did not load)")
        if (entry.kind === "aside") return qsTr("%1 (set aside)").arg(words.label(entry.action))
        return qsTr("%1 (did not load)").arg(words.label(entry.action))
    }
    function resetTitleText(state) {
        const title = state.title
        switch (title.kind) {
        case "saved_keys": return qsTr("Remove your saved keys?")
        case "own_one": return qsTr("Remove your key?")
        case "own_many": return qsTr("Remove your %1 keys?").arg(title.own)
        case "mixed": return qsTr("Remove your %1 keys and the %2 that do not work?").arg(title.own).arg(title.problems)
        case "load": return qsTr("Remove your %1 keys and the %2 that did not load?").arg(title.own).arg(title.problems)
        case "aside_one": return qsTr("Remove your %1 keys and the %2 that is set aside?").arg(title.own).arg(title.problems)
        case "aside_many": return qsTr("Remove your %1 keys and the %2 that are set aside?").arg(title.own).arg(title.problems)
        }
        return ""
    }
    function resetBodyText(state) {
        return state.body === "unreadable"
            ? qsTr("Mailbox cannot read them, so it cannot list them. Every action keeps its built-in keys.")
            : qsTr("Every action keeps its built-in keys.")
    }
    function resetConfirmText(state) {
        const confirm = state.confirm
        if (confirm.kind === "saved_keys") return qsTr("Remove saved keys")
        if (confirm.kind === "one") return qsTr("Remove 1 key")
        return qsTr("Remove %1 keys").arg(confirm.count)
    }
    function resetToastText(toastInfo) {
        if (toastInfo.kind === "saved_keys") return qsTr("Mailbox removed your saved keys")
        if (toastInfo.kind === "keys") return qsTr("Mailbox removed %1 keys").arg(toastInfo.count)
        if (toastInfo.kind === "one_own") return qsTr("Mailbox removed 1 key of your own")
        return qsTr("Mailbox removed %1 keys of your own").arg(toastInfo.count)
    }
    function problemsToastText(info) {
        if (info.kind === "mixed") return qsTr("Mailbox removed %1 keys that did not work").arg(info.count)
        if (info.kind === "aside") return info.count === 1 ? qsTr("Mailbox removed 1 key that was set aside")
            : qsTr("Mailbox removed %1 keys that were set aside").arg(info.count)
        return info.count === 1 ? qsTr("Mailbox removed 1 key that did not load")
            : qsTr("Mailbox removed %1 keys that did not load").arg(info.count)
    }
    function removeProblemToastText(toastInfo) {
        if (toastInfo.kind === "aside")
            return qsTr("Mailbox removed %1, a key that was set aside").arg(words.cap(toastInfo.presses))
        if (toastInfo.kind === "did_not_load")
            return qsTr("Mailbox removed %1, a key that did not load").arg(words.cap(toastInfo.presses))
        return qsTr("Mailbox removed a key that did not load")
    }

    function register(row, order) {
        rowFor[row.action] = row
        const list = rowOrder.filter(r => r.row !== row)
        list.push({ row, order })
        list.sort((a, b) => a.order - b.order)
        rowOrder = list
    }
    function unregister(row) {
        if (rowFor[row.action] === row) delete rowFor[row.action]
        rowOrder = rowOrder.filter(r => r.row !== row)
    }

    // Text search: the start of a word of the label, or the start of a key's text. Key search:
    // a key that is the same press.
    function matches(action) {
        const revision = coreObject.revision
        return revision >= 0 && coreObject.matches(action)
    }
    // The first group with a row on show: it sits 32 px under the search.
    readonly property int firstGroup: coreObject.firstGroup
    readonly property int shownCount: coreObject.shownCount

    // Up, Down, Home and End move between the rows on show, across the groups.
    function moveFocus(row, key) {
        const rows = rowOrder.map(r => r.row).filter(r => r.visible)
        const at = rows.indexOf(row)
        const target = key === Qt.Key_Home ? rows[0] : key === Qt.Key_End ? rows[rows.length - 1]
            : key === Qt.Key_Up ? rows[Math.max(0, at - 1)] : rows[Math.min(rows.length - 1, at + 1)]
        if (target) target.forceActiveFocus(Qt.TabFocusReason)
    }

    // Opens the recorder under `row`; only one is open at a time.
    function record(row, viaKeyboard) {
        const outcome = JSON.parse(coreObject.record(row.action))
        if (!outcome.started) return
        const start = outcome.start
        Qt.callLater(() => row.recorder.start(start))
    }
    // Ends a recording. `viaKeyboard`: true (Esc) or false (Cancel) moves the focus to the row;
    // undefined (another row was clicked, the page changed) leaves it.
    function cancelRecording(viaKeyboard) {
        const previous = coreObject.cancelRecording()
        if (previous === "") return
        const row = rowFor[previous]
        if (row && viaKeyboard !== undefined) row.forceActiveFocus(viaKeyboard ? Qt.TabFocusReason : Qt.MouseFocusReason)
    }
    // Enter kept a key: no toast; the focus goes to the row, never to a × (one more Enter must
    // not remove the key just saved).
    function keep(row, keys) {
        const answer = Keymap.add(row.action, keys)
        if (!coreObject.keepAccepted(answer.ok)) return
        toast.close()
        row.forceActiveFocus(Qt.TabFocusReason)
    }
    // Move it here, Replace it, Replace them.
    function replace(row, keys) {
        const status = row.recorder.status
        const answer = Keymap.add(row.action, keys, true)
        const result = JSON.parse(coreObject.replaceOutcome(row.action, keys, status?.offer ?? "", JSON.stringify(answer)))
        if (!result.ok) return
        const toastInfo = result.toast
        const key = words.cap(toastInfo.keyPresses)
        if (toastInfo.kind === "moved") {
            showToast(qsTr("Mailbox moved %1 to %2").arg(key).arg(words.label(toastInfo.targetAction)))
        } else {
            const parts = toastInfo.removed.map(r => qsTr("%1 from %2").arg(words.cap(r.presses)).arg(words.label(r.action)))
            const removed = parts.length < 2 ? parts.join("") : parts.slice(0, -1).join(", ") + " " + qsTr("and") + " " + parts[parts.length - 1]
            showToast(qsTr("Mailbox added %1 to %2 and removed %3").arg(key).arg(words.label(toastInfo.targetAction)).arg(removed))
        }
        row.forceActiveFocus(Qt.TabFocusReason)
    }
    function removeKey(row, keys, presses, index, viaKeyboard) {
        const answer = Keymap.remove(row.action, keys)
        const result = JSON.parse(coreObject.removeKey(row.action, keys, JSON.stringify(answer)))
        if (!result.ok) return
        showToast(qsTr("Mailbox removed %1 from %2").arg(words.cap(result.presses)).arg(words.label(result.action)))
        const reason = viaKeyboard ? Qt.TabFocusReason : Qt.MouseFocusReason
        Qt.callLater(() => row.focusAfterRemove(index, reason))
    }
    function rowSettled(row) {}

    // The toast of the last act: the core holds where its Undo puts the focus.
    function showToast(text) {
        toast.keyMessage = text
        toast.message = words.plain(text)
        toast.show()
    }
    function undo(viaKeyboard) {
        if (!Keymap.undo()) return
        const focus = undoFocus
        const reason = viaKeyboard ? Qt.TabFocusReason : Qt.MouseFocusReason
        Qt.callLater(() => focusAfterUndo(focus, reason))
    }
    function focusAfterUndo(focus, reason) {
        if (!focus) return
        if (focus.kind === "preset") {
            presetControl.trigger.forceActiveFocus(reason)
            return
        }
        if (focus.kind === "button") {
            const target = focus.button === "problems" ? problemsCard.button
                : focus.problemsFallback ? problemsCard.button : resetFocusButton
            if (target) target.forceActiveFocus(reason)
            return
        }
        if (focus.kind === "problem") {
            problemsCard.removeButtonAt(focus.position)?.forceActiveFocus(reason)
            return
        }
        const row = rowFor[focus.action]
        if (!row) return
        if (focus.kind === "row" || (focus.kind === "key" && !focus.keys)) {
            row.forceActiveFocus(reason)
            return
        }
        if (focus.kind === "key") {
            // The restored key's × on its row, once the row shows it.
            Qt.callLater(() => row.focusKey(focus.keys, reason))
        }
    }

    function removeProblem(position) {
        const problem = problems[position]
        const problemJson = JSON.stringify(problem ?? {})
        const changed = Keymap.removeProblem(position)
        const result = JSON.parse(coreObject.removeProblem(position, problemJson, changed))
        if (!result.ok) return
        showToast(removeProblemToastText(result.toast))
        Qt.callLater(() => {
            const next = problemsCard.removeButtonAt(Math.min(position, problems.length - 1))
            if (next && problems.length > 0) next.forceActiveFocus(Qt.TabFocusReason)
            else search.input.forceActiveFocus(Qt.TabFocusReason)
        })
    }
    function clearProblems() {
        const info = JSON.parse(coreObject.clearProblemsResult())
        Keymap.clearProblems()
        showToast(problemsToastText(info))
        search.input.forceActiveFocus(Qt.TabFocusReason)
    }

    // The preset: it applies at once, with a toast. A key of one's own that would stop working is
    // never set aside unasked: the dialog lists each one first.
    function choosePreset(id) {
        const clashes = Keymap.presetClashes(id)
        const prep = JSON.parse(coreObject.preparePreset(id, JSON.stringify(clashes)))
        if (!prep.ask) {
            switchPreset(id, 0)
            return
        }
        presetDialog.preset = prep.preset
        presetDialog.clashes = prep.clashes
        presetDialog.clashCount = prep.clashCount
        presetDialog.singleClash = prep.singleClash
        presetDialog.open()
    }
    function switchPreset(id, aside) {
        const changed = Keymap.setPreset(id)
        const result = JSON.parse(coreObject.switchPreset(aside, changed))
        if (!result.ok) return
        const name = words.presetName(id)
        showToast(result.toast === "switched" ? qsTr("Mailbox switched to the %1 keys").arg(name)
            : result.toast === "one_aside" ? qsTr("Mailbox switched to the %1 keys and set 1 key aside").arg(name)
            : qsTr("Mailbox switched to the %1 keys and set %2 keys aside").arg(name).arg(result.aside))
    }

    // Reset all: the dialog, then a toast with Undo.
    property Item resetButton: null
    function askReset(button) {
        resetButton = button
        resetDialog.open()
    }
    function resetAll() {
        const info = JSON.parse(coreObject.prepareResetAll())
        Keymap.resetAll()
        resetFocusButton = resetButton
        showToast(resetToastText(info.toast))
        search.input.forceActiveFocus(Qt.TabFocusReason)
    }

    // Key search: the field claims keys as the recorder does; Esc ends it, the focus stays.
    function setKeySearch(on) {
        if (!coreObject.setKeySearch(on)) return
        if (on) {
            searchRecorder.start([])
        } else {
            search.input.forceActiveFocus(Qt.OtherFocusReason)
        }
    }
    // "Clear search": the field is empty and has the focus; a key search with no match leaves
    // its key waiting for the next recorder.
    function clearSearch() {
        coreObject.clearSearch(JSON.stringify(searchRecorder.presses))
        searchRecorder.presses = []
        search.text = ""
        search.input.forceActiveFocus(Qt.OtherFocusReason)
    }

    // A page change or a hidden page ends a recording with no line.
    onVisibleChanged: if (!visible) cancelRecording()

    SettingCard {
        Layout.topMargin: root.narrow ? 24 : 28
        SettingRow {
            title: qsTr("Preset")
            description: qsTr("The set of built-in keys. Your own keys stay saved when you switch.")
            // The arrows only move in the open list: a pick with Enter or a click can ask first.
            Select {
                id: presetControl
                objectName: "keyboardPresetControl"
                Layout.preferredWidth: Theme.px(160)
                label: qsTr("Preset")
                hideLabel: true
                listWidth: 160
                options: Keymap.presets.map(p => ({ value: p.id, label: p.name }))
                value: Keymap.preset
                onActivated: id => root.choosePreset(id)
            }
        }
    }

    KeyboardProblems {
        id: problemsCard
        visible: root.problems.length > 0
        Layout.topMargin: 16
        problems: root.problems
        words: root.words
        onRemoveOne: position => root.removeProblem(position)
        onRemoveAll: root.clearProblems()
        onResetAll: root.askReset(problemsCard.button)
    }

    SearchField {
        id: search
        Layout.fillWidth: true
        Layout.topMargin: 28
        placeholderText: qsTr("Search actions and keys")
        clearable: true
        insetButtons: true
        keyMode: root.keySearch
        keyPresses: root.searchRecorder.pressHints
        forceState: root.keySearch && searchRecorder.activeFocus ? "focus" : ""
        onCleared: root.clearSearch()
        // Esc with a waiting key clears it; the focus stays.
        keyFilter: event => {
            if (event.key === Qt.Key_Escape && root.waiting.length > 0) {
                coreObject.clearWaiting()
                return true
            }
            return false
        }
        trailing: [
            IconButton {
                id: keyButton
                Layout.preferredWidth: 24
                Layout.preferredHeight: 24
                size: "sm"
                icon.name: "keyboard"
                text: qsTr("Search by keys")
                // On: the kit's pressed fill, the icon in fg.
                active: root.keySearch
                forceState: root.keySearch ? "active" : ""
                Accessible.checkable: true
                Accessible.checked: root.keySearch
                onClicked: root.setKeySearch(!root.keySearch)
            }
        ]

        KeyRecorder {
            id: searchRecorder
            refusals: false
            showField: false
            enabled: root.keySearch
            onCancelled: root.setKeySearch(false)
        }
    }

    KeyHint {
        visible: root.keySearch || root.waiting.length > 0
        Layout.fillWidth: true
        Layout.topMargin: 8
        text: root.keySearch ? qsTr("Press keys to find the actions that use them. %1 ends the key search.").arg(root.words.cap(["Esc"]))
            : qsTr("Select an action and press %1 to add %2. %3 clears this key.").arg(root.words.cap(["Enter"]))
                .arg(root.words.cap(root.waiting.map(p => p.hint))).arg(root.words.cap(["Esc"]))
    }

    // The groups: heading, sub line, then one card of rows. A group with no row on show hides.
    Repeater {
        model: root.words.groups.length
        delegate: ColumnLayout {
            id: group
            required property int index
            readonly property var data_: root.words.groups[index]
            readonly property var rows: data_.actions.filter(a => Keymap.actions[a] !== undefined)
            readonly property var shown: rows.filter(a => root.matches(a))
            visible: shown.length > 0
            Layout.fillWidth: true
            // 32 px under the search (its hint), 48 px between groups.
            Layout.topMargin: index === root.firstGroup ? 32 : 48
            spacing: 0
            Accessible.role: Accessible.Grouping
            Accessible.name: data_.name

            // The Settings group heading (17/24 at 500), its sub line 2 px under it (it names keys),
            // then the card 12 px under that.
            Label {
                Layout.fillWidth: true
                style: Theme.text.subtitle
                font.pixelSize: Theme.px(17)
                font.weight: 500
                lineHeight: Theme.px(24)
                color: Theme.fg
                text: group.data_.name
                Accessible.role: Accessible.Heading
            }
            KeyText {
                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                Layout.topMargin: 2
                style: Theme.text.row
                lineHeight: Theme.px(18)
                color: Theme.fgSubtle
                text: root.words.groupSub(group.data_)
            }
            SettingCard {
                Layout.topMargin: 12
                Repeater {
                    model: group.rows.length
                    delegate: KeyboardRow {
                        id: row
                        required property int index
                        action: group.rows[index]
                        page: root
                        words: root.words
                        visible: root.matches(action)
                        first: group.shown[0] === action
                        query: root.query
                        matchKeys: root.keyQuery
                        Component.onCompleted: root.register(row, group.index * 1000 + index)
                        Component.onDestruction: root.unregister(row)
                    }
                }
            }
        }
    }

    // No match: by name, or by keys (with Clear search, which keeps the key waiting). The kit
    // EmptyState's look, with keys in its words.
    SettingCard {
        visible: root.shownCount === 0
        Layout.topMargin: 32
        Item {
            Layout.fillWidth: true
            implicitHeight: empty.implicitHeight + 96
            ColumnLayout {
                id: empty
                anchors { left: parent.left; right: parent.right; top: parent.top; topMargin: 48; leftMargin: 24; rightMargin: 24 }
                spacing: 8
                Rectangle {
                    Layout.alignment: Qt.AlignHCenter
                    Layout.bottomMargin: 6
                    implicitWidth: 40
                    implicitHeight: 40
                    radius: Theme.radiusLg
                    color: Theme.surfaceSelected
                    Icon {
                        anchors.centerIn: parent
                        name: root.keySearch ? "keyboard" : "search"
                        size: 20
                    }
                }
                KeyText {
                    Layout.alignment: Qt.AlignHCenter
                    Layout.fillWidth: true
                    Layout.maximumWidth: implicitWidth
                    horizontalAlignment: Text.AlignHCenter
                    style: Theme.text.heading
                    color: Theme.fg
                    keyTextColor: Theme.fg
                    text: root.keySearch ? qsTr("No action uses %1").arg(root.words.cap(root.searchRecorder.pressHints))
                        : qsTr("No action matches “%1”").arg(root.query)
                }
                ColumnLayout {
                    Layout.alignment: Qt.AlignHCenter
                    Layout.maximumWidth: root.keySearch ? -1 : 360
                    spacing: 0
                    Repeater {
                        model: root.keySearch
                            ? [qsTr("Clear the search, then select an action and press %1.").arg(root.words.cap(["Enter"])),
                               qsTr("Mailbox puts %1 in the recorder.").arg(root.words.cap(root.searchRecorder.pressHints))]
                            : [qsTr("Search by the action's name or by a key such as %1, or select the keyboard button and press the keys.").arg(root.words.cap(Keymap.presses("mail.selectDown")))]
                        delegate: KeyText {
                            required property string modelData
                            Layout.alignment: Qt.AlignHCenter
                            Layout.fillWidth: true
                            Layout.maximumWidth: implicitWidth
                            horizontalAlignment: Text.AlignHCenter
                            style: Theme.text.row
                            lineHeight: Theme.px(22)
                            color: Theme.fgMuted
                            text: modelData
                        }
                    }
                }
                Button {
                    visible: root.keySearch
                    Layout.alignment: Qt.AlignHCenter
                    Layout.topMargin: 8
                    size: "sm"
                    text: qsTr("Clear search")
                    onClicked: root.clearSearch()
                }
            }
        }
    }

    // A dialog's list of keys: the caps in one column, what each is for beside them.
    component KeyList: GridLayout {
        id: keyList
        // [{ presses, text }]
        required property var lines
        Layout.fillWidth: true
        columns: 2
        columnSpacing: 16
        rowSpacing: 8
        Repeater {
            model: keyList.lines.length
            delegate: KeyCaps {
                required property int index
                Layout.row: index
                Layout.column: 0
                Layout.minimumWidth: 64
                presses: keyList.lines[index]?.presses ?? []
            }
        }
        Repeater {
            model: keyList.lines.length
            delegate: KeyText {
                required property int index
                Layout.row: index
                Layout.column: 1
                Layout.fillWidth: true
                style: Theme.text.row
                lineHeight: Theme.px(20)
                color: Theme.fgMuted
                text: keyList.lines[index]?.text ?? ""
            }
        }
    }

    Toast {
        id: toast
        parent: root.overlay
        action: qsTr("Undo")
        onActionClicked: root.undo(toast.actionItem.visualFocus)
        onClosed: if (KeymapEngine.canUndo) Keymap.dropUndo()
    }

    Dialog {
        id: presetDialog
        parent: root.overlay
        property string preset: ""
        // The keys of one's own that the preset would set aside (Keymap.presetClashes).
        property var clashes: []
        property int clashCount: 0
        property bool singleClash: false
        title: qsTr("Switch to the %1 keys?").arg(root.words.presetName(preset))
        body: singleClash
            ? qsTr("1 key of your own clashes with them. Mailbox sets it aside and keeps it saved. It works again when you switch back.")
            : qsTr("%1 keys of your own clash with them. Mailbox sets them aside and keeps them saved. They work again when you switch back.").arg(clashCount)
        confirmText: qsTr("Switch")
        onAccepted: {
            root.switchPreset(preset, clashCount)
            presetControl.trigger.forceActiveFocus(Qt.TabFocusReason)
        }
        onRejected: presetControl.trigger.forceActiveFocus(Qt.TabFocusReason)
        fields: [
            KeyList { lines: presetDialog.clashes.map(c => root.words.problemLine(c)) }
        ]
    }

    Dialog {
        id: resetDialog
        parent: root.overlay
        danger: true
        readonly property int count: root.resetState.count
        readonly property string kind: root.resetState.kind
        readonly property bool unreadable: root.resetState.unreadable
        title: root.resetTitleText(root.resetState)
        body: root.resetBodyText(root.resetState)
        confirmText: root.resetConfirmText(root.resetState)
        onAccepted: root.resetAll()
        onRejected: root.resetButton?.forceActiveFocus(Qt.TabFocusReason)
        fields: [
            KeyList {
                visible: !resetDialog.unreadable && root.resetList.length > 0
                lines: resetDialog.unreadable ? [] : root.resetList
            }
        ]
    }
}
