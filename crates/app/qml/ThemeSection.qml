import QtCore
import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts
import Mailbox.Ui
import Mailbox

// Settings › Appearance › Theme (artboard ThemePicker, in the cards of SettingsLayout; the group
// above it gives the heading): one row per theme, in a grid in a card: Mailbox and the Desktop
// theme first, then the person's themes, then the stock themes. A click puts a theme in
// use; the … menu edits, duplicates, exports, copies or deletes it. A result ("Copied to the
// clipboard", "Saved") shows in the row for 4 s; a deleted theme stays with Undo for 8 s. Add theme
// opens the editor or imports from a file or the clipboard.
ColumnLayout {
    id: root

    // The card order, selection and delete/undo rules live in Mailbox's ThemeEditorCore
    // (`crates/app-core/src/theme_editor.rs`). This item keeps the grid, menus, dialogs, clipboard,
    // timers, signals and localized wording.
    ThemeEditorCore { id: core }

    required property ThemeState themes
    required property QtObject appearance

    // The editor opens for `entry` (null: a new theme from the one in use); `copy` makes a new theme.
    signal editRequested(var entry, bool copy)
    // Import from "file" or "clipboard".
    signal importRequested(string source)

    // { id, text, until } of a short result in a card's subtitle.
    property var result: null
    // { id, entry, theme, wasActive } of a deleted theme while Undo is open.
    property var deleted: null
    readonly property alias addButton: addButton
    readonly property alias grid: grid
    readonly property alias addMenu: addMenu
    readonly property alias cardMenu: cardMenu

    function showResult(id, text) {
        result = { id, text }
        resultTimer.restart()
    }

    readonly property var cards: JSON.parse(core.cards(
        JSON.stringify(themes.entry("mailbox") ?? null),
        JSON.stringify(themes.entry("desktop") ?? null),
        JSON.stringify(themes.list ?? []),
        JSON.stringify(deleted ?? null)))
    // As many rows side by side as fit at 168 px or more, 2 to 4, inside the card's 16 px padding.
    readonly property int columns: Math.max(2, Math.min(4, Math.floor((width - 32 + 8) / (168 + 8))))

    function use(id) {
        const target = core.useTarget(themes.scheme, appearance.themeLight)
        if (target === "themeLight")
            appearance.themeLight = id
        else
            appearance.theme = id
    }

    function copyText(text) {
        clipboard.text = text
        clipboard.selectAll()
        clipboard.copy()
        clipboard.text = ""
    }

    function remove(entry) {
        const request = JSON.parse(core.removeRequest(JSON.stringify(entry ?? null),
            themes.activeId, appearance.themeLight, themes.scheme))
        themes.call("remove", { id: request.id }, answer => {
            const plan = JSON.parse(core.removePlan(JSON.stringify(entry ?? null), JSON.stringify(answer),
                request.wasActive, request.clearThemeLight))
            if (!plan.ok) return
            root.deleted = plan.deleted
            if (plan.useMailbox) root.use("mailbox")
            if (plan.clearThemeLight) appearance.themeLight = ""
            undoTimer.restart()
        })
    }

    function undoDelete() {
        const request = JSON.parse(core.undoRequest(JSON.stringify(deleted ?? null)))
        if (request === null) return
        themes.call("save", { id: request.id, theme: request.theme }, answer => {
            const plan = JSON.parse(core.undoPlan(JSON.stringify(answer), request.wasActive, request.id))
            if (!plan.ok) return
            root.deleted = null
            if (plan.use) root.use(plan.id)
        })
    }

    spacing: 12
    Layout.fillWidth: true

    // The themes, and the row that adds one.
    SettingCard {
        GridLayout {
            id: grid
            Layout.fillWidth: true
            Layout.margins: 15
            columns: root.columns
            columnSpacing: 8
            rowSpacing: 8
            Repeater {
                model: root.cards.length
                delegate: ThemeCard {
                    id: card
                    required property int index
                    readonly property var entry: root.cards[index]
                    readonly property bool isDeleted: !!root.deleted && root.deleted.id === entry.id
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    name: entry.name
                    origin: entry.origin ?? ""
                    colors: entry[root.themes.scheme].palette
                    unavailable: core.cardUnavailable(JSON.stringify(entry), root.themes.desktopFound)
                    deleted: isDeleted
                    below: core.cardBelow(JSON.stringify(entry), isDeleted)
                    selected: !isDeleted && root.themes.activeId === entry.id
                    result: root.result && root.result.id === entry.id ? root.result.text : ""
                    menuOpen: cardMenu.visible && cardMenu.entry === entry
                    onClicked: if (!unavailable && !isDeleted) root.use(entry.id)
                    onMoreClicked: {
                        cardMenu.entry = entry
                        cardMenu.below = below
                        // Under the row, right edges aligned: a right click opens it with the … hidden.
                        cardMenu.popup(card, card.width - cardMenu.width, card.height + 4)
                    }
                    onUndoClicked: root.undoDelete()
                }
            }
        }
        SettingAddRow {
            id: addButton
            text: qsTr("Add theme")
            onClicked: addMenu.popup(addButton, 16, addButton.height + 4)
        }
    }

    SettingCard {
        SettingRow {
            title: qsTr("For light mode")
            description: qsTr("Use another theme for the light version.")
            Select {
                id: lightSelect
                Layout.preferredWidth: Theme.px(240)
                label: qsTr("Theme for light mode")
                hideLabel: true
                options: [{ value: "", label: qsTr("Same theme") }].concat(
                    JSON.parse(core.lightOptions(JSON.stringify(root.cards), root.themes.desktopFound,
                        JSON.stringify(root.deleted ?? null))))
                value: root.appearance.themeLight
                onActivated: v => root.appearance.themeLight = v
            }
        }
    }

    Connections {
        target: root.themes
        function onResult(id, text) { root.showResult(id, text) }
    }
    Timer { id: resultTimer; interval: 4000; onTriggered: root.result = null }
    Timer { id: undoTimer; interval: 8000; onTriggered: root.deleted = null }

    Menu {
        id: addMenu
        cardWidth: 248
        MenuItem { icon.name: "pencil"; text: qsTr("New theme…"); onTriggered: root.editRequested(null, true) }
        MenuSeparator {}
        MenuItem { icon.name: "file"; text: qsTr("Import from a file…"); onTriggered: root.importRequested("file") }
        MenuItem { icon.name: "copy"; text: qsTr("Paste from clipboard…"); onTriggered: root.importRequested("clipboard") }
        MenuSeparator {}
        MenuText { text: qsTr("Reads Mailbox, KDE, qt6ct, base16, base24, pywal, matugen and GTK 4 colors") }
    }

    Menu {
        id: cardMenu
        property var entry: null
        property bool below: false
        readonly property bool own: core.ownTheme(JSON.stringify(entry ?? null))
        cardWidth: 232
        MenuItem { visible: cardMenu.below; height: visible ? implicitHeight : 0; icon.name: "alert"; text: qsTr("Fix colors"); onTriggered: root.editRequested(cardMenu.entry, false) }
        MenuSeparator { visible: cardMenu.below; height: visible ? implicitHeight : 0 }
        MenuItem { visible: cardMenu.own; height: visible ? implicitHeight : 0; icon.name: "pencil"; text: qsTr("Edit"); onTriggered: root.editRequested(cardMenu.entry, false) }
        MenuItem { icon.name: "copy"; text: cardMenu.own ? qsTr("Duplicate") : qsTr("Duplicate and edit"); onTriggered: root.editRequested(cardMenu.entry, true) }
        MenuSeparator {}
        MenuItem {
            visible: core.canExport(JSON.stringify(cardMenu.entry ?? null))
            height: visible ? implicitHeight : 0
            icon.name: "file"
            text: qsTr("Export to file…")
            onTriggered: {
                exportDialog.entry = cardMenu.entry
                exportDialog.selectedFile = exportDialog.currentFolder + "/" + core.exportFileName(cardMenu.entry.name)
                exportDialog.open()
            }
        }
        MenuItem {
            visible: core.canExport(JSON.stringify(cardMenu.entry ?? null))
            height: visible ? implicitHeight : 0
            icon.name: "code"
            text: qsTr("Copy as text")
            onTriggered: {
                const e = cardMenu.entry
                root.copyText(e.theme)
                root.showResult(e.id, qsTr("Copied to the clipboard"))
            }
        }
        MenuSeparator { visible: cardMenu.own; height: visible ? implicitHeight : 0 }
        MenuItem { visible: cardMenu.own; height: visible ? implicitHeight : 0; icon.name: "trash"; danger: true; text: qsTr("Delete"); onTriggered: root.remove(cardMenu.entry) }
    }

    FileDialog {
        id: exportDialog
        property var entry: null
        fileMode: FileDialog.SaveFile
        defaultSuffix: "mailbox-theme"
        nameFilters: [qsTr("Mailbox themes (*.mailbox-theme)")]
        currentFolder: StandardPaths.writableLocation(StandardPaths.DownloadLocation)
        onAccepted: {
            const e = entry
            root.themes.call("export", { id: e.id, file: selectedFile.toString() }, answer => {
                if (!answer.error) root.showResult(e.id, qsTr("Exported"))
            })
        }
    }

    // QClipboard through a text edit's copy(): QML has no clipboard API.
    TextEdit { id: clipboard; visible: false }
}
