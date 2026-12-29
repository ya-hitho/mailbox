import QtCore
import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import Mailbox.Ui
import Mailbox

// Import a theme (artboard ThemeImport). From a file (the system file dialog) or the clipboard;
// every format becomes a seed the engine makes the rest from. The dialog shows the source, both
// versions, the file's own colors, the name and the AAA result. A name in use gets " 2" and a
// Replace button; a file whose own single colors fail AAA offers Import and edit, or Only import.
// Text that is no theme gets an error that names the formats.
Item {
    id: root

    // The import naming and conflict rules live in Mailbox's ThemeEditorCore
    // (`crates/app-core/src/theme_editor.rs`). This item keeps the dialogs, clipboard, file
    // dialog, signals and localized wording.
    ThemeEditorCore { id: core }

    required property ThemeState themes
    // Asks Settings to show a result in the new card ("Imported", "Replaced").
    signal imported(string id, string text)
    // Opens the editor on the imported theme with its failing colors.
    signal editRequested(var entry)

    readonly property alias dialog: dialog
    property var preview: null
    property string error: ""
    property string source: "file"
    readonly property bool below: core.importBelow(JSON.stringify(preview ?? null))
    readonly property var existing: JSON.parse(core.existingTheme(JSON.stringify(preview ?? null), JSON.stringify(themes.list ?? [])))

    function start(source) {
        const plan = JSON.parse(core.importStart(source))
        root.source = plan.source
        error = plan.error
        preview = plan.preview
        if (plan.action === "openFile") {
            fileDialog.open()
            return
        }
        clipboard.text = ""
        clipboard.paste()
        read({ text: clipboard.text })
        clipboard.text = ""
    }

    function read(args) {
        themes.call("import", args, answer => {
            const plan = JSON.parse(core.importResult(JSON.stringify(answer), JSON.stringify(themes.list ?? [])))
            if (!plan.ok) {
                root.error = plan.error
                errorDialog.open()
                return
            }
            root.preview = plan.preview
            nameField.text = plan.name
            dialog.open()
        })
    }

    function freeName(name) {
        return core.freeName(name, JSON.stringify(themes.list ?? []))
    }

    // The theme text with the name the person chose.
    function themeText() {
        return core.importThemeText(preview?.theme ?? "", nameField.text, preview?.name ?? "")
    }

    function save(id, use, edit) {
        const text = themeText()
        themes.call("save", { id, theme: text }, answer => {
            const plan = JSON.parse(core.importSavePlan(JSON.stringify(answer), !!id,
                use, edit, qsTr("Replaced"), qsTr("Imported")))
            if (!plan.ok) return
            if (plan.setTheme) themes.appearance.theme = plan.id
            root.imported(plan.id, plan.text)
            if (plan.edit) Qt.callLater(() => root.editRequested(themes.entry(plan.id)))
        })
    }

    FileDialog {
        id: fileDialog
        fileMode: FileDialog.OpenFile
        nameFilters: [qsTr("Theme files (*.mailbox-theme *.colors *.conf *.yaml *.yml *.json *.css)"), qsTr("All files (*)")]
        currentFolder: StandardPaths.writableLocation(StandardPaths.DownloadLocation)
        onAccepted: root.read({ file: selectedFile.toString() })
    }

    Dialog {
        id: dialog
        cardWidth: 460
        title: root.preview ? qsTr("Import %1").arg(root.preview.name) : ""
        body: !root.preview ? ""
            : root.preview.darkOnly ? qsTr("%1 with dark colors only. Mailbox takes its colors, makes the light version from them and keeps text at AAA contrast.").arg(root.preview.kind)
            : root.preview.lightOnly ? qsTr("%1 with light colors only. Mailbox takes its colors, makes the dark version from them and keeps text at AAA contrast.").arg(root.preview.kind)
            : qsTr("%1. Mailbox takes its colors and keeps text at AAA contrast.").arg(root.preview.kind)
        confirmText: root.below ? qsTr("Import and edit") : qsTr("Import and use")
        extraText: root.existing ? qsTr("Replace %1").arg(root.existing.name) : root.below ? qsTr("Only import") : ""
        onAccepted: root.save("", !root.below, root.below)
        onExtraClicked: root.existing ? root.save(root.existing.id, true, false) : root.save("", false, false)

        fields: [
            Attachment {
                visible: root.source === "file"
                name: root.preview?.file ?? ""
                size: root.preview?.size ? Format.size(root.preview.size) : ""
            },
            RowLayout {
                visible: root.source === "clipboard"
                spacing: 8
                Icon { name: "copy"; size: 14; color: Theme.fgMuted }
                Label { style: Theme.text.row; color: Theme.fgMuted; text: qsTr("From the clipboard") }
            },
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Repeater {
                    model: [["dark", qsTr("Dark")], ["light", qsTr("Light")]]
                    ColumnLayout {
                        required property var modelData
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        spacing: 6
                        ThemeMini { Layout.fillWidth: true; colors: root.preview?.[modelData[0]]?.palette ?? {} }
                        Label { style: Theme.text.caption; color: Theme.fgMuted; text: modelData[1] }
                    }
                }
            },
            ColumnLayout {
                visible: (root.preview?.sourceColors?.length ?? 0) > 0
                spacing: 6
                Label { style: Theme.text.caption; color: Theme.fgMuted; text: qsTr("Colors in the file") }
                Row {
                    spacing: 2
                    Repeater {
                        model: root.preview?.sourceColors ?? []
                        Rectangle { required property string modelData; width: 16; height: 12; radius: 2; color: modelData; border.width: 1; border.color: Theme.line }
                    }
                }
            },
            TextField {
                id: nameField
                Layout.fillWidth: true
                label: qsTr("Name")
                hint: root.existing ? qsTr("A theme named %1 exists. Mailbox adds this one as %2.").arg(root.existing.name).arg(nameField.text) : ""
            },
            RowLayout {
                spacing: 8
                Icon { name: root.below ? "alert" : "check"; size: 14; color: root.below ? Theme.warning : Theme.success }
                Label {
                    Layout.fillWidth: true
                    style: Theme.text.caption
                    color: Theme.fgMuted
                    wrapMode: Text.WordWrap
                    text: root.below ? qsTr("Some colors are below AAA (7:1). After the import, use Fix colors in the editor")
                                     : qsTr("Every text color meets AAA (7:1)")
                }
            }
        ]
    }

    Dialog {
        id: errorDialog
        title: root.source === "file" ? qsTr("Mailbox could not import this file") : qsTr("Mailbox could not import the clipboard text")
        body: root.error + " " + qsTr("Mailbox can import its own themes and KDE, qt6ct, base16, base24, pywal, matugen and GTK 4 colors.")
        confirmText: root.source === "file" ? qsTr("Choose another file") : qsTr("Paste again")
        cancelText: qsTr("Close")
        onAccepted: root.start(root.source)
    }

    // QClipboard through a text edit's paste(): QML has no clipboard API.
    TextEdit { id: clipboard; visible: false }
}
