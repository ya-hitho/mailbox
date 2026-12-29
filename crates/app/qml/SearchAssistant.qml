import QtCore
import QtQuick
import Mailbox
import Mailbox.Ui

// What the mail search field teaches and finishes (artboard Search popover). One popover under
// the field, only while it has focus, and only for one of three reasons: the word under the caret
// is empty (every filter in words, and the recent searches), a filter waits for its value (a
// picker), or a finished clause is not a query (the parser's message and the values that work).
// While you type a plain word it stays closed, so the results stay in view, and grey text
// finishes the word. The teach line shows the query text of what has the focus. The mail list
// never moves: the popover sits on top of it, and query errors never go to the list's footer.
// The rules and state live in Mailbox's SearchAssistantCore (`crates/app-core/src/search_assistant.rs`).
QtObject {
    id: assistant

    required property SearchField field
    // The thread list: its query error, and `queryProblem` for a typed clause.
    required property var threads
    // The sidebar accounts: their folder rows are the Folder picker's folders.
    property var accounts: []

    property SearchAssistantCore core: SearchAssistantCore { id: coreObject }
    readonly property var st: JSON.parse(coreObject.stateJson || "{}")

    // Writable state forwarded to the core so existing callers keep the same properties.
    property alias pendingKey: coreObject.pendingKey
    property alias pendingStart: coreObject.pendingStart
    property alias dismissed: coreObject.dismissed
    property alias committed: coreObject.committed
    property alias kb: coreObject.kb

    // The labels stay in QML for qsTr.
    readonly property string labelsJson: JSON.stringify({
        "from": qsTr("From"), "to": qsTr("To"), "subject": qsTr("Subject"),
        "in": qsTr("Folder"), "unread": qsTr("Unread"), "starred": qsTr("Starred"),
        "attachment": qsTr("Attachment"), "after": qsTr("Date"), "automated": qsTr("Automated"),
        "hintFilter": qsTr("Filter"), "hintFrom": qsTr("From"), "hintFolder": qsTr("Folder"),
        "teachSameAs": qsTr("Same as"), "teachTypeIt": qsTr("Type it:"), "teachBecomes": qsTr("Becomes"),
        "roleInbox": qsTr("Inbox"), "roleSent": qsTr("Sent"), "roleDrafts": qsTr("Drafts"),
        "roleArchive": qsTr("Archive"), "roleStarred": qsTr("Starred"), "roleSpam": qsTr("Spam"),
        "roleTrash": qsTr("Trash"),
        "isUnread": qsTr("Unread"), "isStarred": qsTr("Starred"), "isAutomated": qsTr("Automated"),
        "hasAttachment": qsTr("Attachment"), "pickDate": qsTr("Pick a date…")
    })

    // The date rows need QML's locale and new Date(); the core builds and filters the options.
    readonly property string dateContextJson: {
        const key = valueKey
        const problem = problemKey
        return buildDateContext(key, problem)
    }
    function buildDateContext(key, problemKey) {
        const today = new Date()
        const ago = n => new Date(today.getFullYear(), today.getMonth(), today.getDate() - n)
        const year = new Date(today.getFullYear(), 0, 1)
        const day = d => d.toLocaleDateString(Format.locale, "MMM d")
        const row = (label, hint, date) => ({ label: label, hint: hint, iso: iso(date) })
        return JSON.stringify({
            after: [
                row(qsTr("Today"), day(today), today),
                row(qsTr("Last 7 days"), qsTr("since %1").arg(day(ago(7))), ago(7)),
                row(qsTr("Last 30 days"), qsTr("since %1").arg(day(ago(30))), ago(30)),
                row(qsTr("This year"), qsTr("since %1").arg(day(year)), year)
            ],
            before: [
                row(qsTr("Today"), qsTr("before %1").arg(day(today)), today),
                row(qsTr("A week ago"), qsTr("before %1").arg(day(ago(7))), ago(7)),
                row(qsTr("A month ago"), qsTr("before %1").arg(day(ago(30))), ago(30)),
                row(qsTr("This year"), qsTr("before %1").arg(day(year)), year)
            ]
        })
    }

    readonly property var filterList: st.filterList ?? []
    readonly property var shownFilters: st.shownFilters ?? []
    readonly property bool focused: field.input.activeFocus
    readonly property string text: field.text
    readonly property int caret: field.input.cursorPosition
    readonly property string word: coreObject.word
    readonly property int wordStart: st.wordStart ?? 0
    readonly property int wordEnd: st.wordEnd ?? 0
    readonly property var typedKey: st.typedKey ?? null
    readonly property string valueKey: coreObject.valueKey
    readonly property string valueText: coreObject.valueText
    readonly property var valueOptions: st.valueOptions ?? []
    readonly property string queryError: st.queryError ?? ""
    readonly property string problemToken: st.problemToken ?? ""
    readonly property int problemStart: st.problemStart ?? -1
    readonly property int problemEnd: st.problemEnd ?? -1
    readonly property string problemKey: coreObject.problemKey
    readonly property bool problemShown: st.problemShown ?? false
    readonly property var problemOptions: st.problemOptions ?? []
    readonly property string mode: st.mode ?? ""
    readonly property var currentOptions: st.currentOptions ?? []
    readonly property int current: coreObject.current
    readonly property bool queryEmpty: st.queryEmpty ?? true
    readonly property var recentSearches: st.recentSearches ?? []
    readonly property var recentShown: (st.recentShownRows ?? []).map(r => ({
        words: (r.chips ?? []).map(c => field.chipWords(c)), text: r.text ?? ""
    }))
    readonly property var completion: st.completion ?? null
    readonly property var teach: JSON.parse(coreObject.teachJson || "[\"\",\"\"]")

    property MailboxSettings store: MailboxSettings {
        location: AppInfo.settingsFile
        category: "search"
        // The last three searches of this profile, newest first: [{ chips, text, names }].
        property string recent: "[]"
    }

    // Counts the people loads, so the bindings that ask for people ask again.
    property int peopleLoads: 0
    function people(value) {
        if (peopleLoads < 0) return []
        try { return JSON.parse(Composer.searchPeople(value)) } catch (e) { return [] }
    }
    function peopleJson(value) {
        if (peopleLoads < 0) return "[]"
        try {
            const text = Composer.searchPeople(value)
            return text && text.length ? text : "[]"
        } catch (e) { return "[]" }
    }
    function folders() { return st.folders ?? [] }
    function matches(label, value) { return coreObject.matches(label, value) }
    function optionsFor(key, value) {
        const peopleText = (key === "from" || key === "to") ? peopleJson(value) : "[]"
        return JSON.parse(coreObject.optionsFor(key, value, peopleText, dateContextJson))
    }
    function quoted(value) { return coreObject.quoted(value) }
    function iso(d) { return coreObject.isoDate(d.getFullYear(), d.getMonth() + 1, d.getDate()) }

    function applyAction(action) {
        if (!action || action.kind === "none") return
        if (action.kind === "date") {
            datePicker.key = action.key
            datePicker.start = action.start
            datePicker.end = action.end
            datePicker.active = true
            datePicker.item.open()
            return
        }
        if (action.kind === "field") {
            if (action.names !== undefined) field.names = action.names
            if (action.chips !== undefined) field.chips = action.chips
            if (action.text !== undefined) field.text = action.text
            if (action.cursor !== undefined) field.input.cursorPosition = action.cursor
        }
    }
    function commit(clause, start, end, person) {
        applyAction(JSON.parse(coreObject.commit(clause, start, end, person ? JSON.stringify(person) : "")))
    }
    function pickFilter(filter, start, end) {
        applyAction(JSON.parse(coreObject.pickFilter(filter ? JSON.stringify(filter) : "null", start, end)))
    }
    function pickOption(option) {
        applyAction(JSON.parse(coreObject.pickOption(option ? JSON.stringify(option) : "null")))
    }
    function commitTyped() {
        const clause = coreObject.typedClause()
        if (threads.queryProblem(clause) !== "") return false
        applyAction(JSON.parse(coreObject.commitTyped()))
        return true
    }
    function pickRecent(index) {
        applyAction(JSON.parse(coreObject.pickRecent(index)))
    }
    function acceptCompletion() {
        applyAction(JSON.parse(coreObject.acceptCompletion()))
    }
    // Keeps this search on top of the recent ones.
    function save() { coreObject.save() }

    // Inputs the core derives no answer for: people comes from Composer, the date rows from QML's
    // clock and locale. They go in on change instead of through bindings, so a core update never
    // re-enters a binding that writes the core (QML reports that as a binding loop).
    function updatePeopleValue() {
        const value = valueKey === "from" || valueKey === "to" ? peopleJson(valueText) : "[]"
        if (coreObject.peopleValueJson !== value) coreObject.peopleValueJson = value
    }
    function updatePeopleWord() {
        const w = word
        const value = w.length >= 2 && !w.includes(":") ? peopleJson(w) : "[]"
        if (coreObject.peopleWordJson !== value) coreObject.peopleWordJson = value
    }
    function updatePeopleProblem() {
        const key = problemKey
        const value = key === "from" || key === "to" ? peopleJson("") : "[]"
        if (coreObject.peopleProblemJson !== value) coreObject.peopleProblemJson = value
    }
    function updateDateContext() {
        const value = buildDateContext(valueKey, problemKey)
        if (coreObject.dateContextJson !== value) coreObject.dateContextJson = value
    }
    function updateTeachIndex() {
        const index = assistant.popover ? assistant.popover.teachIndex : -1
        if (coreObject.teachIndex !== index) coreObject.teachIndex = index
    }

    // Each key goes here first; true when the popover or the completion used it.
    function keys(event) {
        const k = event.key
        const name = k === Qt.Key_Return || k === Qt.Key_Enter ? "enter"
            : k === Qt.Key_Escape ? "escape"
            : k === Qt.Key_Down ? "down"
            : k === Qt.Key_Up ? "up"
            : k === Qt.Key_Left ? "left"
            : k === Qt.Key_Right ? "right"
            : k === Qt.Key_Tab ? "tab" : ""
        if (name === "") return false
        const outcome = JSON.parse(coreObject.keys(name, event.modifiers === Qt.NoModifier))
        if (outcome.action) applyAction(outcome.action)
        if (outcome.needTyped) {
            if (commitTyped()) return true
            if (outcome.needTyped.enter) coreObject.committed = true
            return outcome.needTyped.tab
        }
        return outcome.handled
    }

    property list<QtObject> parts: [
        Binding { target: coreObject; property: "text"; value: assistant.text },
        Binding { target: coreObject; property: "caret"; value: assistant.caret },
        Binding { target: coreObject; property: "chipsJson"; value: JSON.stringify(assistant.field.chips ?? []) },
        Binding { target: coreObject; property: "namesJson"; value: JSON.stringify(assistant.field.names ?? {}) },
        Binding { target: coreObject; property: "focused"; value: assistant.focused },
        Binding { target: coreObject; property: "searching"; value: assistant.threads ? assistant.threads.searching : false },
        Binding { target: coreObject; property: "threadQueryError"; value: assistant.threads ? assistant.threads.queryError : "" },
        Binding { target: coreObject; property: "dateOpen"; value: assistant.datePicker.active },
        Binding { target: coreObject; property: "accountsJson"; value: JSON.stringify(assistant.accounts ?? []) },
        Binding { target: coreObject; property: "labelsJson"; value: assistant.labelsJson },
        Connections {
            target: coreObject
            function onValueKeyChanged() {
                assistant.updatePeopleValue()
                assistant.updatePeopleProblem()
                assistant.updateDateContext()
            }
            function onValueTextChanged() { assistant.updatePeopleValue() }
            function onWordChanged() { assistant.updatePeopleWord() }
            function onProblemKeyChanged() {
                assistant.updatePeopleProblem()
                assistant.updateDateContext()
            }
        },
        Connections {
            target: assistant
            function onPeopleLoadsChanged() {
                assistant.updatePeopleValue()
                assistant.updatePeopleWord()
                assistant.updatePeopleProblem()
            }
        },
        Connections {
            target: assistant.popover
            function onTeachIndexChanged() { assistant.updateTeachIndex() }
        },
        Binding { target: assistant.field; property: "pendingLabel"; value: assistant.filterList.find(f => f.name === assistant.pendingKey)?.label ?? "" },
        Binding { target: assistant.field; property: "completion"; value: assistant.completion?.rest ?? "" },
        Binding { target: assistant.field; property: "completionHint"; value: assistant.completion?.hint ?? "" },
        // In focus, the field marks a clause only once it is finished; out of focus, always.
        Binding { target: assistant.field; property: "problem"; value: assistant.problemShown || !assistant.focused ? assistant.queryError : "" },
        Binding { target: assistant.field; property: "problemStart"; value: assistant.problemStart },
        Binding { target: assistant.field; property: "problemEnd"; value: assistant.problemEnd },
        Connections {
            target: assistant.field
            function onCleared() { assistant.pendingKey = "" }
            function onPendingCancelled() { assistant.pendingKey = "" }
            function onCompletionAccepted() { assistant.acceptCompletion() }
        },
        Connections {
            target: Composer
            function onPeopleLoaded() { assistant.peopleLoads += 1 }
        },
        Connections {
            target: assistant.field.input
            function onAccepted() { assistant.save() }
            function onActiveFocusChanged() {
                if (assistant.field.input.activeFocus) Composer.loadPeople()
            }
        },
        Connections {
            target: coreObject
            function onRecentJsonChanged() {
                if (assistant.store.recent !== coreObject.recentJson)
                    assistant.store.recent = coreObject.recentJson
            }
        },
        SearchAssist {
            id: assist
            field: assistant.field
            shown: assistant.mode !== ""
            // The reader and the sidebar take no focus on a click: the press takes it out.
            onPressedOutside: {
                assistant.dismissed = true
                assistant.field.input.focus = false
            }
            mode: assistant.mode
            filters: assistant.shownFilters
            recent: assistant.recentShown
            options: assistant.currentOptions
            problem: assistant.queryError
            currentIndex: assistant.current
            teachLead: assistant.teach[0]
            teachCode: assistant.teach[1]
            onFilterPicked: index => assistant.pickFilter(assistant.shownFilters[index], assistant.wordStart, assistant.wordEnd)
            onRecentPicked: index => assistant.pickRecent(index)
            onOptionPicked: index => assistant.pickOption(assistant.currentOptions[index])
        }
    ]
    readonly property SearchAssist popover: assist

    Component.onCompleted: {
        field.keyFilter = keys
        coreObject.recentJson = store.recent ?? "[]"
        field.names = JSON.parse(coreObject.initialNames(JSON.stringify(field.names ?? {})))
        updatePeopleValue()
        updatePeopleWord()
        updatePeopleProblem()
        updateDateContext()
        updateTeachIndex()
    }

    // "Pick a date…": the kit's date picker under the field.
    property Loader datePicker: Loader {
        // A popup needs a window: the field's.
        parent: assistant.field
        property string key
        property int start
        property int end
        active: false
        sourceComponent: DateTimePicker {
            // The input, so the focus goes back into it when the picker closes.
            anchor: assistant.field.input
            allowPast: true
            dateOnly: true
            showSendSummary: false
            label: qsTr("Pick a date")
            confirmText: qsTr("Choose date")
            onAccepted: date => assistant.commit(assistant.datePicker.key + ":" + assistant.iso(date), assistant.datePicker.start, assistant.datePicker.end)
            onClosed: Qt.callLater(() => assistant.datePicker.active = false)
        }
    }
}
