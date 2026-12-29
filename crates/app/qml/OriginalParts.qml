import QtQuick
import QtQuick.Layouts
import QtQuick.Templates as T
import Mailbox
import Mailbox.Ui

// Parts (artboards ViewOriginalParts, PartsFile, NarrowParts): the MIME tree, and the part that is
// chosen in it with its type, its sizes and its text. In a narrow window the tree has the whole
// width, and a chosen part covers it.
FocusScope {
    id: root

    // Parts tree, name, icon and inspection decisions live in Mailbox's ReaderWindowsCore.
    ReaderWindowsCore { id: partsCore }

    required property OriginalMessage message
    required property var parts
    // The colors of the code (OriginalFrame).
    required property string colors
    property bool narrow: false
    property bool wrap: true
    property int current: -1
    // Multipart rows that the person closed, by their index.
    property var closed: ({})
    // What `inspect` found in the parts, by their index.
    property var found: ({})
    property bool decoded: true
    readonly property var part: parts[current] ?? null
    // The rows that show: [{ part, at }].
    readonly property var rows: JSON.parse(partsCore.visibleRows(JSON.stringify(parts ?? []), JSON.stringify(closed ?? {})))
    signal wrapToggled(bool on)
    signal sourceRequested(real at)
    signal previewRequested(int part)
    signal saveRequested(int part)

    function nameOf(p) {
        const plan = JSON.parse(partsCore.partNamePlan(JSON.stringify(p ?? null)))
        if (plan.kind === "fileName") return Format.fileName(plan.value)
        if (plan.kind === "label") {
            switch (plan.labelKey) {
            case "plainText": return qsTr("Plain text")
            case "html": return qsTr("HTML")
            case "calendar": return qsTr("Calendar event")
            case "attachedMessage": return qsTr("Attached message")
            case "image": return qsTr("Image")
            }
            return plan.fallback
        }
        return plan.value ?? ""
    }
    function iconOf(p) { return partsCore.partIcon(JSON.stringify(p ?? null)) }
    function encodingOf(p) { return partsCore.partEncoding(JSON.stringify(p ?? null)) }
    function choose(at) {
        const plan = JSON.parse(partsCore.choosePlan(JSON.stringify(parts ?? []), JSON.stringify(closed ?? {}),
            JSON.stringify(found ?? {}), at))
        if (plan.kind === "toggle") {
            closed = Object.assign({}, closed, { [plan.at]: plan.closed })
            return
        }
        if (plan.kind !== "select") return
        current = plan.current
        decoded = true
        if (plan.inspect) message.inspect(plan.current)
    }
    readonly property var facts: {
        if (!part) return []
        const p = part, info = found[current] ?? null
        const list = [{ label: qsTr("Type"), value: p.contentType, mono: true },
                      { label: qsTr("Encoding"), value: encodingOf(p) || (p.encoding ? qsTr("%1 (not encoded)").arg(p.encoding) : qsTr("None")) },
                      { label: qsTr("Size"), value: encodingOf(p) && p.sent !== p.size ? qsTr("%1 · %2 as sent").arg(Format.size(p.size)).arg(Format.size(p.sent)) : Format.size(p.size) }]
        if (p.disposition) list.push({ label: qsTr("Disposition"), value: p.disposition, mono: true })
        if (!p.shown) {
            list.push({ label: qsTr("SHA-256"), value: info?.sha256 ?? "", mono: true })
            const kind = { image: qsTr("%1 image"), pdf: "%1", audio: qsTr("%1 audio"), video: qsTr("%1 video") }[info?.kind]
            if (kind && info.format)
                list.push({ label: qsTr("Looks like"), value: info.damaged ? qsTr("Not a %1. The content does not match the type.").arg(kind.arg(info.format))
                                                                          : qsTr("A %1. The content matches the type.").arg(kind.arg(info.format)) })
        } else {
            list.push({ label: qsTr("In Mailbox"), value: qsTr("The reader shows this part.") })
        }
        return list
    }

    Component.onCompleted: {
        // The part that the reader shows is the first to look at.
        const at = partsCore.initialPart(JSON.stringify(parts ?? []), narrow)
        if (at >= 0) choose(at)
    }
    onCurrentChanged: text.reload()
    onDecodedChanged: text.reload()

    Connections {
        target: root.message
        function onInspected(part, info) {
            const plan = JSON.parse(partsCore.inspectedPlan(JSON.stringify(root.found ?? {}), part, String(info ?? "")))
            if (plan.changed) root.found = Object.assign({}, root.found, { [plan.part]: plan.info })
        }
    }

    RowLayout {
        anchors.fill: parent
        spacing: 0

        Rectangle {
            visible: !root.narrow || !root.part
            Layout.fillHeight: true
            Layout.fillWidth: root.narrow
            Layout.preferredWidth: 380
            Layout.maximumWidth: root.narrow ? Number.POSITIVE_INFINITY : 380
            color: Theme.surface
            ListView {
                id: tree
                objectName: "originalTree"
                anchors.fill: parent
                clip: true
                interactive: false
                topMargin: 8
                bottomMargin: 8
                model: root.rows
                activeFocusOnTab: true
                keyNavigationEnabled: true
                highlightFollowsCurrentItem: false
                Accessible.role: Accessible.Tree
                Accessible.name: qsTr("Parts")
                Keys.onReturnPressed: currentItem?.clicked()
                Keys.onSpacePressed: currentItem?.clicked()
                T.ScrollBar.vertical: ScrollBar { scrolling: treeScroller.scrolling }
                delegate: T.AbstractButton {
                    id: node
                    required property var modelData
                    required property int index
                    readonly property var part: modelData.part
                    readonly property bool selected: modelData.at === root.current
                    width: ListView.view.width
                    implicitHeight: part.multipart ? 32 : 48
                    leftPadding: 16 + 20 * Math.min(8, part.depth)
                    rightPadding: 18
                    hoverEnabled: true
                    focusPolicy: Qt.NoFocus
                    text: root.nameOf(part)
                    Accessible.role: Accessible.TreeItem
                    Accessible.name: [text, subtitle.text, part.multipart ? "" : Format.size(part.size), part.shown ? qsTr("shown in the reader") : ""].filter(Boolean).join(", ")
                    Accessible.selected: selected
                    onClicked: {
                        tree.currentIndex = index
                        root.choose(modelData.at)
                    }
                    background: Item {
                        Rectangle {
                            anchors { fill: parent; leftMargin: 8; rightMargin: 8 }
                            radius: Theme.radiusMd
                            color: node.selected ? Theme.surfaceSelected : node.pressed ? Theme.surfacePressed : node.hovered ? Theme.surfaceHover : "transparent"
                        }
                        FocusRing {
                            anchors { fill: parent; leftMargin: 10; rightMargin: 10; topMargin: 2; bottomMargin: 2 }
                            visible: tree.activeFocus && node.ListView.isCurrentItem
                            radius: Theme.radiusSm
                        }
                    }
                    contentItem: RowLayout {
                        spacing: 8
                        Icon {
                            name: node.part.multipart ? "chevron-right" : root.iconOf(node.part)
                            size: node.part.multipart ? 14 : 16
                            rotation: node.part.multipart && !root.closed[node.modelData.at] ? 90 : 0
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 0
                            Label {
                                Layout.fillWidth: true
                                style: node.part.multipart ? Theme.text.caption : Theme.text.row
                                font.weight: node.part.multipart ? Font.Normal : Font.Medium
                                color: node.part.multipart ? Theme.fgSubtle : Theme.fg
                                elide: Text.ElideRight
                                text: node.text
                            }
                            Label {
                                id: subtitle
                                visible: !node.part.multipart
                                Layout.fillWidth: true
                                style: Theme.text.caption
                                color: Theme.fgSubtle
                                elide: Text.ElideRight
                                text: node.part.multipart ? "" : [node.part.mime, node.part.encoding, /^inline/i.test(node.part.disposition) ? "inline" : ""].filter(Boolean).join(" · ")
                            }
                        }
                        Badge { visible: node.part.shown; text: qsTr("Shown") }
                        Label { visible: !node.part.multipart; style: Theme.text.caption; color: Theme.fgSubtle; font.features: { "tnum": 1 } text: Format.size(node.part.size) }
                    }
                }
            }
            WheelScroller { id: treeScroller; anchors.fill: parent; flickable: tree }
        }
        Separator { visible: !root.narrow; vertical: true }

        ColumnLayout {
            visible: root.part !== null
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 14
                Layout.bottomMargin: 12
                Layout.leftMargin: root.narrow ? 8 : 20
                Layout.rightMargin: 16
                spacing: 8
                IconButton { visible: root.narrow; icon.name: "chevron-left"; text: qsTr("Back to the parts"); onClicked: root.current = -1 }
                Label { Layout.fillWidth: true; style: Theme.text.heading; elide: Text.ElideRight; text: root.part ? root.nameOf(root.part) : "" }
                Button { objectName: "partSource"; visible: !root.narrow; variant: "ghost"; size: "sm"; icon.name: "code"; text: qsTr("Show in source"); onClicked: root.sourceRequested(root.part.at) }
                IconButton { visible: root.narrow; size: "sm"; icon.name: "code"; text: qsTr("Show in source"); onClicked: root.sourceRequested(root.part.at) }
                Button { objectName: "partPreview"; visible: !root.narrow && !(root.part?.shown ?? true); variant: "ghost"; size: "sm"; icon.name: "eye"; text: qsTr("Preview"); onClicked: root.previewRequested(root.current) }
                IconButton { visible: root.narrow && !(root.part?.shown ?? true); size: "sm"; icon.name: "eye"; text: qsTr("Preview"); onClicked: root.previewRequested(root.current) }
                Button { objectName: "partSave"; visible: !root.narrow; size: "sm"; icon.name: "download"; text: qsTr("Save part"); onClicked: root.saveRequested(root.current) }
                IconButton { visible: root.narrow; size: "sm"; icon.name: "download"; text: qsTr("Save part"); onClicked: root.saveRequested(root.current) }
            }
            ColumnLayout {
                Layout.fillWidth: true
                Layout.leftMargin: root.narrow ? 16 : 20
                Layout.rightMargin: 20
                Layout.bottomMargin: 16
                spacing: 6
                Repeater {
                    model: root.facts
                    RowLayout {
                        id: fact
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: 12
                        Label { Layout.alignment: Qt.AlignTop; Layout.preferredWidth: root.narrow ? 88 : 112; style: Theme.text.row; color: Theme.fgSubtle; text: fact.modelData.label }
                        TextEdit {
                            Layout.fillWidth: true
                            Layout.preferredWidth: 0
                            readOnly: true
                            selectByMouse: true
                            activeFocusOnTab: false
                            textFormat: TextEdit.PlainText
                            wrapMode: TextEdit.Wrap
                            renderType: Text.NativeRendering
                            font.family: fact.modelData.mono ? Theme.fontMono : Theme.fontSans
                            font.pixelSize: Theme.px(fact.modelData.mono ? 12 : 13)
                            color: Theme.fg
                            selectionColor: Theme.highlight
                            selectedTextColor: Theme.fg
                            text: fact.modelData.value
                            Accessible.role: Accessible.StaticText
                            Accessible.name: fact.modelData.label + ": " + text
                        }
                    }
                }
            }
            Separator { visible: root.part?.text ?? false }
            RowLayout {
                visible: root.part?.text ?? false
                Layout.fillWidth: true
                Layout.topMargin: 8
                Layout.leftMargin: root.narrow ? 16 : 20
                Layout.rightMargin: 16
                Layout.bottomMargin: 8
                spacing: 10
                Segmented {
                    label: qsTr("View")
                    options: [{ value: true, label: qsTr("Decoded") }, { value: false, label: qsTr("As sent") }]
                    value: root.decoded
                    onActivated: v => root.decoded = v
                }
                Item { Layout.fillWidth: true }
                WrapSwitch { on: root.wrap; onToggled: on => root.wrapToggled(on) }
            }
            Separator {}
            SourceView {
                id: text
                objectName: "partText"
                visible: root.part?.text ?? false
                Layout.fillWidth: true
                Layout.fillHeight: true
                narrow: root.narrow
                wrap: root.wrap
                name: qsTr("The text of the part")
                lines: SourceLines { colors: root.colors }
                function reload() {
                    const plan = JSON.parse(partsCore.reloadPlan(JSON.stringify(root.parts ?? []), root.current,
                        root.message.key, root.decoded))
                    if (plan.show) lines.show(plan.key, plan.part, plan.decoded)
                }
                Component.onCompleted: reload()
            }
            Item {
                visible: !(root.part?.text ?? true)
                Layout.fillWidth: true
                Layout.fillHeight: true
                EmptyState {
                    anchors.centerIn: parent
                    width: Math.min(parent.width, implicitWidth)
                    icon: "file"
                    title: qsTr("This part is not text")
                    body: qsTr("Preview it, or save it to open it in another app.")
                    room: parent.height
                }
            }
        }
    }
}
