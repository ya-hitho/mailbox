import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import Mailbox
import Mailbox.Ui

// A Mailbox file comes in (artboard MoveIn, screens file-*; docs/adr/0030): its password when it
// has one, what to take from it, the import, and what came in. At first start and in Settings ›
// Import and export, on the page of the account setup.
//     FileImport { firstRun: true; settings: () => moved.all(); onClosed: …; onFinished: name => … }
// It opens the file dialog itself and stays hidden (`shown`) until a file is chosen: the page
// under it shows on. An import that runs already shows at once. MailboxFile does the work, and
// goes on when this page is gone; Main.qml writes the settings that came in.
Rectangle {
    id: root

    SettingsMiscCore { id: core }

    // No account is here yet: the settings of the file come in too, unless the person says no.
    property bool firstRun: false
    // Every setting now, as JSON (MovedSettings.all).
    property var settings: () => "{}"
    // Seams for tests: the bridge, the system's file dialog and the browser.
    property QtObject file: MailboxFile
    property var openDialog: d => d.open()
    property var openUrl: url => Qt.openUrlExternally(url)

    // Nothing came in, or the person goes back.
    signal closed()
    // "Open the inbox": `name` is the first new account ("": none is new).
    signal finished(string name)

    readonly property bool shown: view !== ""
    // Accounts came in, or can at any moment: the first start does not end under this page.
    readonly property bool busy: ["running", "summary"].includes(view)

    // ---- The state ----

    readonly property var answer: JSON.parse(file.importState)
    readonly property string answered: answer.state ?? ""
    // The file's path and password, to open it again. Only here, and gone with this page.
    property string path: ""
    property string password: ""
    // What is in the file, and what the person takes.
    property var plan: null
    property var take: ({})
    // The person gave a password: its page stays while the file opens.
    property bool unlocking: false
    // "" | opening | locked | newer | damaged | unreadable | room (no space to open it) | choose |
    // running | summary | ended
    readonly property string view: core.fileImportView(answered, plan !== null, unlocking)
    onAnsweredChanged: settle()
    Component.onCompleted: {
        if (["done", "stopped", "failed"].includes(answered)) file.closeFile()
        settle()
        swap()
        if (view === "") openDialog(dialog)
    }
    function settle() {
        const step = JSON.parse(core.fileImportSettle(JSON.stringify(answer), firstRun))
        if (!step.apply) return
        plan = answer
        take = step.take
    }

    function open(url) {
        const step = JSON.parse(core.fileImportOpen(String(url)))
        path = step.path
        password = step.password
        unlocking = step.unlocking
        plan = null
        passwordField.text = ""
        file.openFile(step.path, step.password)
    }
    function unlock() {
        const step = JSON.parse(core.fileImportUnlock(passwordField.text, answered))
        if (!step.apply) return
        password = step.password
        unlocking = step.unlocking
        file.openFile(path, password)
    }
    function again() {
        const step = JSON.parse(core.fileImportAgain(path, password))
        if (step.action === "openDialog") return openDialog(dialog)
        plan = null
        unlocking = false
        file.openFile(step.path, step.password)
    }
    function close() {
        const step = JSON.parse(core.fileImportClose())
        if (step.closeFile) file.closeFile()
        if (step.signal === "closed") closed()
    }
    function back() {
        const step = JSON.parse(core.fileImportBack(view))
        if (step.action === "done") return done()
        if (step.action === "close") close()
    }
    function done() {
        const step = JSON.parse(core.fileImportDone(JSON.stringify(answer)))
        file.closeFile()
        finished(step.name)
    }
    function start() {
        if (!primaryButton.enabled) return
        const step = JSON.parse(core.fileImportStart(JSON.stringify(take)))
        if (step.start) file.importFile(step.take, settings())
    }
    // Sign-ins come with their accounts.
    function toggle(part) {
        const step = JSON.parse(core.fileImportToggle(JSON.stringify(take), JSON.stringify(plan ?? null), part))
        take = step.take
    }
    function primary() {
        switch (JSON.parse(core.fileImportPrimary(shownView)).action) {
        case "unlock": return unlock()
        case "openReleases":
            root.openUrl("https://github.com/ya-hitho/mailbox/releases")
            close()
            return
        case "chooseFile": return openDialog(dialog)
        case "again": return again()
        case "start": return start()
        case "stop": return file.stopImport()
        case "done": return done()
        }
    }

    FileDialog {
        id: dialog
        title: qsTr("Choose a Mailbox file")
        nameFilters: [qsTr("Mailbox file (*.mailbox)"), qsTr("All files (*)")]
        onAccepted: root.open(String(selectedFile))
        onRejected: if (!root.shown) root.closed()
    }

    // ---- The words ----

    readonly property var words: {
        const from = plan ? qsTr("Exported on %1").arg(Format.locale.toString(new Date(plan.exportedAt * 1000), "d MMMM yyyy")) : ""
        const name = answer.file ?? ""
        switch (shownView) {
        case "opening": return [qsTr("Opening the file"), name]
        case "locked": return [qsTr("This file has a password"), name]
        case "newer": return [qsTr("This file needs a newer Mailbox"),
            qsTr("A newer version of Mailbox exported it. Update Mailbox, then import the file again.")]
        case "damaged": return [qsTr("Mailbox could not read this file"),
            qsTr("The file is damaged or not complete. Copy it again from the other computer, or export a new one. Nothing changed here.")]
        case "unreadable": return [qsTr("Mailbox could not read this file"),
            qsTr("The file is gone, or this computer does not let Mailbox open it. Nothing changed here.")]
        case "room": return [qsTr("There is not enough free space"),
            qsTr("Mailbox needs space to unlock the file. Free some space, then try again. Nothing changed here.")]
        case "choose": return [qsTr("Import from Mailbox"), from]
        case "running": return [qsTr("Importing"), from]
        case "summary": return [firstRun || (answer.added ?? 0) > 0 ? qsTr("Your Mailbox is here") : qsTr("The import is done"),
            qsTr("New mail syncs from your accounts now.")]
        case "ended": return [qsTr("The import did not finish"),
            qsTr("What came in stays. Import the file again to add the rest: nothing comes in twice.")]
        }
        return ["", ""]
    }
    readonly property var rowState: JSON.parse(core.fileImportRows(JSON.stringify(plan ?? null), JSON.stringify(take), firstRun))
    readonly property int newAccounts: rowState.newAccounts
    function partName(part) {
        switch (part) {
        case "accounts": return qsTr("Accounts")
        case "signIns": return qsTr("Passwords and sign-ins")
        case "settings": return qsTr("Settings")
        }
        return ""
    }
    function partDetail(item) {
        const detail = item.detail
        switch (detail.kind) {
        case "oneAccount": return qsTr("1 account")
        case "accountsCount": return qsTr("%1 accounts").arg(detail.count)
        case "allHere": return qsTr("All are here already")
        case "newAndKnown": return qsTr("%1 new, %2 already here").arg(detail.new).arg(detail.known)
        case "noNewSignIn": return qsTr("No new sign-in")
        case "appearanceKeyboardMore": return qsTr("Appearance, keyboard and more")
        case "replacesSettings": return qsTr("Replaces the settings here")
        }
        return ""
    }
    // The parts in the file: [{ part, name, detail, off }].
    readonly property var parts: rowState.parts.map(item => ({
        part: item.part,
        name: partName(item.part),
        detail: partDetail(item),
        off: item.off
    }))
    // Their names alone, for the rows: a new choice keeps each row and its focus.
    readonly property string partNames: rowState.partNames
    readonly property string note: {
        switch (rowState.note) {
        case "safe": return qsTr("Mailbox never deletes or replaces your accounts when it imports.")
        case "noPasswordsOne":
            return qsTr("Mailbox never deletes or replaces your accounts when it imports.") + " "
                + qsTr("This file has no passwords, so you sign in to the new account.")
        case "noPasswordsMany":
            return qsTr("Mailbox never deletes or replaces your accounts when it imports.") + " "
                + qsTr("This file has no passwords, so you sign in to the new accounts.")
        }
        return ""
    }
    function stepObject(step) {
        if (step.kind === "accounts") {
            return { state: step.state, label: qsTr("Accounts"),
                meta: step.metaKind === "added" ? qsTr("%1 added").arg(step.added)
                    : step.metaKind === "nothingNew" ? qsTr("nothing new") : "" }
        }
        if (step.kind === "failed") {
            return { state: step.state,
                label: step.failed.length === 1 ? qsTr("1 account did not come in") : qsTr("%1 accounts did not come in").arg(step.failed.length),
                detail: step.failed.join(", ") + (step.why ? "\n" + step.why : "") }
        }
        if (step.kind === "askSignIn") {
            return { state: step.state,
                label: step.askSignIn === 1 ? qsTr("Sign in to 1 account") : qsTr("Sign in to %1 accounts").arg(step.askSignIn),
                detail: qsTr("The file has no sign-in for it. Open Settings › Accounts.") }
        }
        return { state: step.state, label: qsTr("Settings") }
    }
    readonly property var steps: JSON.parse(core.fileImportSteps(JSON.stringify(answer), JSON.stringify(take), shownView)).map(stepObject)

    // ---- The page ----

    // The view on show: it follows `view` in the middle of the page's fade.
    property string shownView: ""
    onViewChanged: {
        const step = JSON.parse(core.fileImportTransition(view, shownView))
        if (step.action === "swap") swap()
        else if (step.action === "change") page.changeStep()
    }
    function swap() {
        shownView = view
        page.contentY = 0
        Qt.callLater(focusStep)
    }
    function focusStep() {
        if (!visible) return
        if (shownView === "locked") passwordField.input.forceActiveFocus(Qt.OtherFocusReason)
        else if (primaryButton.visible) primaryButton.forceActiveFocus(Qt.OtherFocusReason)
        else root.forceActiveFocus()
    }

    // For tests.
    readonly property alias primaryButton: primaryButton
    readonly property alias secondaryButton: secondaryButton
    readonly property alias passwordField: passwordField
    readonly property alias stepList: stepList
    readonly property alias title: words.title
    function row(part) {
        for (let i = 0; i < rows.count; i++) if (rows.itemAt(i).modelData === part) return rows.itemAt(i)
        return null
    }

    visible: shown
    readonly property bool islands: Theme.islands && width >= Theme.widthMedium
    color: islands ? Theme.navGround : Theme.canvas
    Rectangle {
        visible: root.islands
        anchors { fill: parent; margins: 6 }
        radius: Theme.radiusMd
        color: Theme.island
    }

    Keys.onEscapePressed: back()
    Keys.onReturnPressed: primary()
    Keys.onEnterPressed: primary()

    // A quick look at a small file shows no page of its own.
    property bool openingShown: false
    onAnswerChanged: if (answered !== "opening") openingShown = false
    Timer {
        running: root.answered === "opening" && !root.openingShown
        interval: Theme.timing.delaySpinner
        onTriggered: root.openingShown = true
    }

    OnboardPage {
        id: page
        anchors.fill: parent
        visible: root.shownView !== "opening" || root.openingShown
        columnWidth: root.shownView === "choose" ? 440 : 380
        step: stepColumn
        onStepSwapped: root.swap()

        readonly property int sceneSize: root.shownView === "choose" ? 120 : 200
        OnboardScene {
            Layout.alignment: Qt.AlignHCenter
            Layout.preferredWidth: page.sceneSize
            Layout.preferredHeight: Math.round(page.sceneSize * 182 / 160)
            kind: "mail"
            size: page.sceneSize
            ground: root.islands ? Theme.island : Theme.canvas
            mode: root.shownView === "running" ? "syncing" : root.shownView === "opening" ? "waiting" : "rest"
        }
        ColumnLayout {
            id: stepColumn
            Layout.fillWidth: true
            spacing: 0

            OnboardWords {
                id: words
                title: root.words[0]
                body: root.words[1]
            }
            // The slot (.ob-form, 320 px; the choice is wide).
            ColumnLayout {
                Layout.alignment: Qt.AlignHCenter
                Layout.fillWidth: false
                Layout.preferredWidth: root.shownView === "choose" ? 440 : 320
                Layout.topMargin: 24
                spacing: 14

                TextField {
                    id: passwordField
                    visible: root.shownView === "locked"
                    Layout.fillWidth: true
                    label: qsTr("Password")
                    icon: "lock"
                    echoMode: TextInput.Password
                    readOnly: root.answered === "opening"
                    error: root.answer.wrong === true && text === root.password
                        ? qsTr("This password does not open the file. Try again.") : ""
                }
                ColumnLayout {
                    visible: root.shownView === "choose"
                    Layout.fillWidth: true
                    spacing: 2
                    Accessible.role: Accessible.List
                    Accessible.name: inFile.text
                    Label {
                        id: inFile
                        Layout.fillWidth: true
                        Layout.bottomMargin: 2
                        style: Theme.text.caption
                        font.weight: Font.Medium
                        color: Theme.fgMuted
                        text: qsTr("In this file")
                    }
                    Repeater {
                        id: rows
                        model: root.partNames ? root.partNames.split(" ") : []
                        delegate: ImportRow {
                            required property string modelData
                            required property int index
                            readonly property var part: root.parts.find(p => p.part === modelData) ?? null
                            divider: index > 0
                            name: part?.name ?? ""
                            detail: part?.detail ?? ""
                            off: part?.off ?? false
                            on: root.take[modelData] === true
                            onToggled: root.toggle(modelData)
                        }
                    }
                }
                Label {
                    visible: root.shownView === "choose" && text !== ""
                    Layout.fillWidth: true
                    style: Theme.text.caption
                    color: Theme.fgMuted
                    wrapMode: Text.WordWrap
                    text: root.note
                }
                SetupSteps {
                    id: stepList
                    visible: ["running", "summary"].includes(root.shownView) && root.steps.length > 0
                    Layout.fillWidth: true
                    steps: root.steps
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    spacing: 6
                    Button {
                        id: primaryButton
                        visible: root.shownView !== "opening"
                        Layout.fillWidth: true
                        variant: root.shownView === "running" ? "secondary" : "primary"
                        size: "lg"
                        enabled: root.shownView === "locked" ? passwordField.text !== ""
                            : root.shownView !== "choose" || Object.values(root.take).some(on => on)
                        loading: root.shownView === "locked" && root.answered === "opening"
                        loadingLabel: qsTr("Unlocking…")
                        text: ({
                            locked: qsTr("Unlock"),
                            newer: qsTr("Open releases"),
                            damaged: qsTr("Choose another file"),
                            unreadable: qsTr("Choose another file"),
                            room: qsTr("Try again"),
                            choose: qsTr("Import"),
                            running: qsTr("Cancel"),
                            summary: qsTr("Open the inbox"),
                            ended: qsTr("Import again")
                        })[root.shownView] ?? ""
                        onClicked: root.primary()
                    }
                    Button {
                        id: secondaryButton
                        // Another file, or the page before.
                        readonly property bool other: ["locked", "newer"].includes(root.shownView)
                        visible: !["running", "summary"].includes(root.shownView)
                        Layout.fillWidth: true
                        variant: "ghost"
                        size: "lg"
                        text: other ? qsTr("Choose another file") : root.shownView === "opening" ? qsTr("Cancel") : qsTr("Back")
                        onClicked: other ? root.openDialog(dialog) : root.close()
                    }
                }
            }
        }
    }
}
