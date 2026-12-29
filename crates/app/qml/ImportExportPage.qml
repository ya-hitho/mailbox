import QtCore
import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import Mailbox
import Mailbox.Ui

// Settings › Import and export (artboard SettingsLayout, views io-*; docs/adr/0030). Export: the
// parts that go into one Mailbox file, its password, and under them what the export does or did.
// Import: a Mailbox file (FileImport) or the accounts of other mail apps (AddAccount).
//     ImportExportPage { accounts: …; settings: () => moved.all(); onFileRequested: …;
//                        onAccountsRequested: …; onNotice: (text, action, run) => … }
SettingsPage {
    id: root

    SettingsMiscCore { id: core }

    // The accounts here.
    property var accounts: []
    // Every setting now, as JSON (MovedSettings.all).
    property var settings: () => "{}"
    // Migrate's answer (AddAccount.mailApps), or null until it comes.
    property var mailApps: null
    // Seams for tests: the bridge, and the system's file dialog.
    property QtObject file: MailboxFile
    property var openDialog: d => d.open()

    signal fileRequested()
    signal accountsRequested()
    signal notice(string text, string action, var run)

    title: qsTr("Import and export")
    lede: qsTr("Move your Mailbox to another computer, or keep a copy of it.")

    readonly property var pageState: JSON.parse(core.importExportState(file.exportState, file.importState))
    readonly property var exporting: pageState.exporting
    readonly property bool importing: pageState.importing
    readonly property string exported: pageState.exported
    readonly property bool working: pageState.working

    // ---- What goes into the file ----

    property bool withAccounts: true
    property bool withSettings: true
    property bool withSignIns: false
    property bool lockChosen: false
    readonly property string choiceState: JSON.stringify({
        accounts: withAccounts, settings: withSettings, signIns: withSignIns, lock: lockChosen
    })
    readonly property var ready: JSON.parse(core.importExportReady(choiceState, password.text, repeat.text, repeat.input.activeFocus))
    readonly property bool anything: ready.anything
    // A file with sign-ins always has a password.
    readonly property bool locked: ready.locked
    readonly property bool passwordReady: ready.passwordReady
    readonly property bool passwordsDiffer: ready.passwordsDiffer

    function applyChoice(updates) {
        if ("accounts" in updates) root.withAccounts = updates.accounts
        if ("settings" in updates) root.withSettings = updates.settings
        if ("signIns" in updates) root.withSignIns = updates.signIns
        if ("lock" in updates) root.lockChosen = updates.lock
    }
    // A new choice: what the last export said is about another file.
    function choose(change) {
        const step = JSON.parse(core.importExportChoose(working, exported))
        if (!step.apply) return
        change()
        if (step.closeExport) file.closeExport()
    }
    function exportTo(url) {
        file.exportFile(core.importExportPayload(choiceState, locked, password.text, String(url)), settings())
    }
    onExportedChanged: {
        const step = JSON.parse(core.importExportExported(exported, JSON.stringify(pageState.exporting ?? null)))
        if (!step.done) return
        password.text = ""
        repeat.text = ""
        const path = step.path
        notice(qsTr("Exported to %1").arg(step.base), qsTr("Show in folder"), () => file.showInFolder(path))
    }

    FileDialog {
        id: dialog
        title: qsTr("Export your Mailbox")
        fileMode: FileDialog.SaveFile
        defaultSuffix: "mailbox"
        nameFilters: [qsTr("Mailbox file (*.mailbox)")]
        currentFolder: StandardPaths.writableLocation(StandardPaths.DocumentsLocation)
        onAccepted: root.exportTo(selectedFile)
    }
    function chooseTarget() {
        const folder = StandardPaths.writableLocation(StandardPaths.DocumentsLocation)
        const name = core.importExportTargetName(Qt.formatDate(new Date(), "yyyy-MM-dd"))
        dialog.selectedFile = folder + "/" + encodeURIComponent(name)
        openDialog(dialog)
    }

    // ---- The words under the parts ----

    // The line under the parts: { tone: "" | ok | danger, text }.
    readonly property var statusInfo: JSON.parse(core.importExportStatus(exported, anything))
    readonly property var status: {
        const info = statusInfo
        switch (info.kind) {
        case "done": {
            const e = exporting
            const at = new Date(e.at)
            const today = Format.startOfDay(at) === Format.startOfDay(new Date())
            const day = today ? qsTr("today") : qsTr("on %1").arg(Format.monthDay(at, false))
            const time = at.toLocaleTimeString(Format.locale, Locale.ShortFormat)
            return { tone: info.tone, text: qsTr("Exported %1 at %2 to %3").arg(day).arg(time).arg(e.folder) }
        }
        case "full": return { tone: info.tone, text: qsTr("The disk is full. Free some space, then export again.") }
        case "failed": return { tone: info.tone, text: qsTr("Mailbox could not write the file. Choose another folder, then export again.") }
        case "empty": return { tone: info.tone, text: qsTr("Choose at least one part") }
        case "ready": return { tone: info.tone, text: qsTr("About 60 KB") }
        }
        return { tone: "", text: "" }
    }

    // ---- Other mail apps ----

    readonly property var appsInfo: JSON.parse(core.importExportApps(mailApps === null || mailApps === undefined ? "null" : JSON.stringify(mailApps)))
    readonly property var offered: appsInfo.offered
    readonly property int offeredCount: appsInfo.count
    readonly property string appsText: {
        const info = appsInfo
        switch (info.kind) {
        case "looking": return qsTr("Looking for other mail apps on this computer")
        case "none": return qsTr("No other mail apps found on this computer")
        case "allHere": return qsTr("Every account of your other mail apps is here already")
        }
        const names = info.names.slice()
        const last = names.pop()
        const who = names.length > 0 ? qsTr("%1 and %2").arg(names.join(", ")).arg(last) : last
        return info.count === 1 ? qsTr("%1: 1 account you can add").arg(who) : qsTr("%1: %2 accounts you can add").arg(who).arg(info.count)
    }

    // For tests.
    readonly property alias passwordField: password
    readonly property alias repeatField: repeat
    readonly property alias lockSwitch: lockSwitch
    readonly property alias exportButton: exportButton
    readonly property alias statusLabel: statusLabel
    readonly property alias fileButton: fileButton
    readonly property alias appsButton: appsButton
    function part(name) {
        return { accounts: accountsPart, settings: settingsPart, signIns: signInsPart }[name]
    }

    // ---- Parts ----

    // One part of the file (.io-part): its box, its name, what it is, and a count on the right.
    component Part: Item {
        id: part
        property string name
        property string description
        property string meta
        property bool on: false
        property bool divider: true
        readonly property alias box: box
        signal toggled()

        Layout.fillWidth: true
        implicitHeight: line.implicitHeight + 24
        Rectangle {
            visible: part.divider
            anchors { top: parent.top; left: parent.left; right: parent.right; leftMargin: 16; rightMargin: 16 }
            height: 1
            color: Theme.lineStrong
        }
        TapHandler {
            enabled: !root.working
            gesturePolicy: TapHandler.ReleaseWithinBounds
            onTapped: part.toggled()
        }
        HoverHandler { id: partHover; enabled: !root.working; cursorShape: Qt.PointingHandCursor }
        RowLayout {
            id: line
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 16; rightMargin: 16 }
            spacing: 12
            Item {
                Layout.alignment: Qt.AlignTop
                Layout.preferredWidth: 14
                Layout.preferredHeight: 20
                Checkbox {
                    id: box
                    anchors.centerIn: parent
                    checkable: false
                    checked: part.on
                    enabled: !root.working
                    forceState: partHover.hovered && !hovered ? "hover" : ""
                    text: part.name
                    Accessible.description: part.description
                    onClicked: part.toggled()
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                Label {
                    Layout.fillWidth: true
                    style: Theme.text.heading
                    font.weight: 500
                    lineHeight: Theme.px(20)
                    color: root.working ? Theme.fgMuted : Theme.fg
                    elide: Text.ElideRight
                    text: part.name
                }
                Label {
                    visible: text !== ""
                    Layout.fillWidth: true
                    style: Theme.text.row
                    color: Theme.fgSubtle
                    wrapMode: Text.WordWrap
                    text: part.description
                }
            }
            Label {
                visible: text !== ""
                Layout.alignment: Qt.AlignTop
                style: Theme.text.caption
                lineHeight: Theme.px(20)
                color: Theme.fgMuted
                text: part.meta
            }
        }
    }
    SettingGroup {
        title: qsTr("Export")
        subtitle: qsTr("Choose what goes into the file. Your mail and events sync again from your accounts.")
        SettingCard {
            Part {
                id: accountsPart
                divider: false
                name: qsTr("Accounts")
                description: qsTr("Servers, names, colors and signatures")
                meta: root.accounts.length === 1 ? qsTr("1 account") : qsTr("%1 accounts").arg(root.accounts.length)
                on: root.withAccounts
                onToggled: root.choose(() => root.applyChoice(JSON.parse(core.importExportToggle("accounts", root.choiceState, false))))
            }
            Part {
                id: settingsPart
                name: qsTr("Settings")
                description: qsTr("Appearance, keyboard, notifications, privacy and your themes")
                on: root.withSettings
                onToggled: root.choose(() => root.applyChoice(JSON.parse(core.importExportToggle("settings", root.choiceState, false))))
            }
            Part {
                id: signInsPart
                name: qsTr("Passwords and sign-ins")
                description: qsTr("You do not sign in again on the other computer.")
                on: root.withSignIns
                // A sign-in is nothing without its account.
                onToggled: root.choose(() => root.applyChoice(JSON.parse(core.importExportToggle("signIns", root.choiceState, false))))
            }
            SettingRow {
                title: qsTr("Lock the file with a password")
                description: root.withSignIns
                    ? qsTr("Always on for a file with passwords and sign-ins. Mailbox cannot recover a lost password.")
                    : qsTr("Nobody can open the file without it. Mailbox cannot recover a lost password.")
                Switch {
                    id: lockSwitch
                    text: qsTr("Lock the file with a password")
                    hideLabel: true
                    enabled: !root.withSignIns && !root.working
                    checked: root.locked
                    onToggled: {
                        const on = checked
                        root.choose(() => root.applyChoice(JSON.parse(core.importExportToggle("lock", root.choiceState, on))))
                        checked = Qt.binding(() => root.locked)
                    }
                }
            }
            GridLayout {
                visible: root.locked && !root.working
                Layout.fillWidth: true
                Layout.leftMargin: 16
                Layout.rightMargin: 16
                Layout.bottomMargin: 14
                columns: root.narrow ? 1 : 2
                uniformCellWidths: true
                columnSpacing: 12
                rowSpacing: 12
                TextField {
                    id: password
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignTop
                    label: qsTr("Password")
                    icon: "lock"
                    echoMode: TextInput.Password
                }
                TextField {
                    id: repeat
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignTop
                    label: qsTr("Repeat the password")
                    icon: "lock"
                    echoMode: TextInput.Password
                    error: root.passwordsDiffer ? qsTr("The two passwords are different.") : ""
                }
            }

            // What the export does or did, and its one button (.io-foot).
            Item {
                Layout.fillWidth: true
                implicitHeight: Math.max(56, foot.implicitHeight + 24)
                Rectangle {
                    anchors { top: parent.top; left: parent.left; right: parent.right; leftMargin: 16; rightMargin: 16 }
                    height: 1
                    color: Theme.lineStrong
                }
                RowLayout {
                    id: foot
                    anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 16; rightMargin: 16 }
                    spacing: 24
                    ColumnLayout {
                        visible: root.working
                        Layout.fillWidth: true
                        spacing: 6
                        Label {
                            id: workLabel
                            Layout.fillWidth: true
                            style: Theme.text.caption
                            color: Theme.fgMuted
                            text: qsTr("Writing the file")
                        }
                        ProgressLine {
                            Layout.fillWidth: true
                            value: -1
                            Accessible.name: workLabel.text
                        }
                    }
                    RowLayout {
                        visible: !root.working
                        Layout.fillWidth: true
                        spacing: 6
                        Icon {
                            visible: root.status.tone !== ""
                            Layout.alignment: Qt.AlignTop
                            Layout.topMargin: 1
                            name: root.status.tone === "ok" ? "check" : "alert"
                            size: 14
                            color: statusLabel.color
                        }
                        Label {
                            id: statusLabel
                            Layout.fillWidth: true
                            style: Theme.text.caption
                            color: root.status.tone === "danger" ? Theme.danger : Theme.fgMuted
                            wrapMode: Text.WordWrap
                            text: root.status.text
                            Accessible.role: Accessible.StatusBar
                            Accessible.name: text
                        }
                    }
                    Button {
                        id: exportButton
                        variant: root.working ? "secondary" : "primary"
                        enabled: root.working || (root.anything && root.passwordReady)
                        text: root.working ? qsTr("Cancel") : qsTr("Export…")
                        onClicked: root.working ? root.file.stopExport() : root.chooseTarget()
                    }
                }
            }
        }
    }

    SettingGroup {
        title: qsTr("Import")
        SettingCard {
            SettingRow {
                title: qsTr("Mailbox file")
                description: qsTr("A file that Mailbox exported on this or another computer")
                Button {
                    id: fileButton
                    text: root.importing ? qsTr("Show the import") : qsTr("Choose file…")
                    onClicked: root.fileRequested()
                }
            }
            SettingRow {
                title: qsTr("Other mail apps")
                description: root.appsText
                Button {
                    id: appsButton
                    text: qsTr("Add accounts…")
                    enabled: root.offeredCount > 0
                    onClicked: root.accountsRequested()
                }
            }
        }
    }
}
