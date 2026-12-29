import QtQuick
import QtQuick.Layouts
import QtQuick.Templates as T
import Mailbox
import Mailbox.Ui

// The lines of a message's source, or of one of its parts, as code (artboards ViewOriginalSource,
// ViewOriginalSourceBody): numbers, the theme's code colors, folds of long base64. Only the lines on
// screen exist, so the selection is the view's own: it goes over rows, folds and the screen's edges,
// and Ctrl C copies the source itself (SourceLines.copy), folded lines too.
//     SourceView { lines: SourceLines { … }; wrap: true; name: qsTr("Source") }
T.Control {
    id: root

    // Selection ranges, word picks and row marks live in Mailbox's ReaderWindowsCore.
    ReaderWindowsCore { id: sourceCore }

    required property SourceLines lines
    property bool wrap: true
    property bool narrow: false
    // What a screen reader calls the text.
    property string name
    readonly property alias view: view
    readonly property alias menu: menu
    readonly property int lineHeight: Theme.px(20)

    // The selection: where the press was and where the pointer is, each { row, place } (a UTF-16
    // place in the row), or null.
    property var from: null
    property var to: null
    readonly property var range: JSON.parse(sourceCore.selectionRange(JSON.stringify(from ?? null), JSON.stringify(to ?? null)))
    readonly property bool hasSelection: range !== null

    function clearSelection() { from = null; to = null }
    function selectAll() {
        const plan = JSON.parse(sourceCore.selectAllRange(view.count))
        from = plan.from
        to = plan.to
    }
    function copy() {
        const plan = JSON.parse(sourceCore.copyPlan(JSON.stringify(range ?? null)))
        if (plan.kind === "copy") lines.copy(plan.row, plan.place, plan.toRow, plan.toPlace)
    }
    function toTop() { view.positionViewAtBeginning() }
    // Puts a row under the view's top edge (Show in source).
    function showRow(row) {
        scroller.halt()
        view.positionViewAtIndex(row, ListView.Beginning)
    }
    // Brings the current match into view, in the middle when it was out of it.
    function showMatch() {
        const at = lines.currentPlace()
        if (at.x < 0) return
        scroller.halt()
        const item = view.itemAtIndex(at.x)
        if (!item || item.y < view.contentY || item.y + item.height > view.contentY + view.height)
            view.positionViewAtIndex(at.x, ListView.Center)
        view.forceLayout()
        const shown = view.itemAtIndex(at.x)
        if (!shown) return
        const box = shown.line.positionToRectangle(Math.min(at.y, shown.line.length))
        const p = shown.line.mapToItem(view.contentItem, box.x, box.y)
        // A long line that wraps is higher than the view; one that does not is wider.
        if (p.y < view.contentY || p.y + box.height > view.contentY + view.height)
            view.contentY = scroller.clamp(p.y - view.height / 2, scroller.minY(), scroller.maxY())
        if (p.x < view.contentX + 80 || p.x > view.contentX + view.width - 80)
            view.contentX = scroller.clamp(p.x - view.width / 2, 0, Math.max(0, view.contentWidth - view.width))
    }
    // The { row, place } under a point of the view.
    function placeAt(x, y) {
        const inside = Math.max(0, Math.min(view.height - 1, y))
        const p = root.mapToItem(view.contentItem, x, inside)
        const item = view.itemAt(20, p.y)
        if (!item) return p.y < view.originY + 1 ? { row: 0, place: 0 } : { row: view.count - 1, place: 1000000 }
        const inLine = item.line.mapFromItem(view.contentItem, p.x, p.y)
        const place = item.foldLines > 0 ? 0 : item.line.positionAt(inLine.x, Math.max(0, Math.min(item.line.height - 1, inLine.y)))
        return { row: item.index, place }
    }
    function selectWord(at) {
        const line = view.itemAtIndex(at.row)?.line
        if (!line) return
        const text = line.getText(0, line.length)
        const plan = JSON.parse(sourceCore.wordRange(text, at.place))
        from = { row: at.row, place: plan.from }
        to = { row: at.row, place: plan.to }
    }

    onWrapChanged: view.contentX = 0
    Accessible.role: Accessible.EditableText
    Accessible.name: name
    Accessible.readOnly: true
    focusPolicy: Qt.StrongFocus

    Keys.onPressed: event => {
        if (event.matches(StandardKey.Copy)) {
            root.copy()
            event.accepted = true
        } else if (event.matches(StandardKey.SelectAll)) {
            root.selectAll()
            event.accepted = true
        } else {
            scroller.key(event)
        }
    }
    Keys.onMenuPressed: menu.popupFromKeyboard(view)

    Connections {
        target: root.lines
        function onLoaded() { root.clearSelection() }
    }

    // Under the view: the rows take no press, a fold's button takes its own.
    MouseArea {
        id: pointer
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        cursorShape: Qt.IBeamCursor
        preventStealing: true
        property real doubled: 0
        onPressed: mouse => {
            root.forceActiveFocus(Qt.MouseFocusReason)
            if (mouse.button === Qt.RightButton) {
                menu.popup(root, mouse.x, mouse.y)
                return
            }
            const at = root.placeAt(mouse.x, mouse.y)
            if (Date.now() - doubled < Application.styleHints.mouseDoubleClickInterval) {
                // The third press takes the line.
                doubled = 0
                const plan = JSON.parse(sourceCore.wholeRowRange(JSON.stringify(at)))
                root.from = plan.from
                root.to = plan.to
            } else {
                const plan = JSON.parse(sourceCore.pressSelection(JSON.stringify(at),
                    (mouse.modifiers & Qt.ShiftModifier) !== 0, !!root.from))
                if (plan.kind === "extend") root.to = plan.to
                else if (plan.kind === "set") {
                    root.from = plan.from
                    root.to = plan.to
                }
            }
        }
        onDoubleClicked: mouse => {
            if (mouse.button !== Qt.LeftButton) return
            doubled = Date.now()
            root.selectWord(root.placeAt(mouse.x, mouse.y))
        }
        onPositionChanged: mouse => { if (pressedButtons & Qt.LeftButton && doubled === 0) root.to = root.placeAt(mouse.x, mouse.y) }
        onReleased: doubledEnd.restart()
        Timer { id: doubledEnd; interval: Application.styleHints.mouseDoubleClickInterval; onTriggered: pointer.doubled = 0 }
        // A drag past an edge scrolls on.
        Timer {
            readonly property real past: pointer.mouseY < 0 ? pointer.mouseY : Math.max(0, pointer.mouseY - pointer.height)
            interval: 16
            repeat: true
            running: (pointer.pressedButtons & Qt.LeftButton) !== 0 && past !== 0
            onTriggered: {
                view.contentY = scroller.clamp(view.contentY + past / 3, scroller.minY(), scroller.maxY())
                root.to = root.placeAt(pointer.mouseX, pointer.mouseY)
            }
        }
    }

    FontMetrics { id: metrics; font: digit.font }
    // Rich text puts the glyphs at the foot of a line of a fixed height; the numbers (Label) sit in
    // its middle, as in the design. This brings the code up to them.
    readonly property int lift: {
        const free = lineHeight - Math.round(metrics.ascent) - Math.round(metrics.descent)
        return free - Math.floor(free / 2)
    }
    TextMetrics {
        id: digit
        font.family: Theme.fontMono
        font.pixelSize: Theme.px(12)
        text: "0"
    }

    ListView {
        id: view
        anchors.fill: parent
        clip: true
        interactive: false
        reuseItems: true
        model: root.lines
        topMargin: 10
        bottomMargin: 10
        contentWidth: root.wrap ? width : Math.max(width, root.gutter + root.lines.columns * digit.advanceWidth + 20)
        boundsBehavior: Flickable.StopAtBounds

        delegate: RowLayout {
            id: row
            required property int index
            required property string number
            required property string html
            required property bool part
            required property int foldLines
            required property real foldBytes
            readonly property alias line: line

            // The part of the selection in this row; the rows that a drag crosses follow it.
            function mark() {
                const plan = JSON.parse(sourceCore.markPlan(JSON.stringify(root.range ?? null), index,
                    foldLines, line.length))
                if (!plan.selected) return line.deselect()
                line.select(plan.from, plan.to)
            }
            Connections {
                target: root
                function onRangeChanged() { row.mark() }
            }
            ListView.onReused: mark()

            width: ListView.view.contentWidth
            spacing: 0
            Label {
                Layout.alignment: Qt.AlignTop
                Layout.topMargin: row.part ? 10 : 0
                Layout.preferredWidth: root.gutter
                Layout.minimumWidth: root.gutter
                Layout.maximumWidth: root.gutter
                rightPadding: root.narrow ? 12 : 20
                horizontalAlignment: Text.AlignRight
                font.family: Theme.fontMono
                font.weight: Font.Normal
                font.pixelSize: Theme.px(12)
                lineHeight: root.lineHeight
                color: Theme.fgDisabled
                text: row.number
                Accessible.ignored: true
            }
            TextEdit {
                id: line
                visible: row.foldLines === 0
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                Layout.minimumHeight: root.lineHeight
                Layout.topMargin: row.part ? 10 : 0
                Layout.rightMargin: 20
                // Presses go to the area below.
                enabled: false
                readOnly: true
                textFormat: TextEdit.RichText
                wrapMode: root.wrap ? TextEdit.Wrap : TextEdit.NoWrap
                persistentSelection: true
                renderType: Text.NativeRendering
                font.family: Theme.fontMono
                font.pixelSize: Theme.px(12)
                transform: Translate { y: -root.lift }
                tabStopDistance: 4 * digit.advanceWidth
                color: Theme.fgMuted
                selectionColor: Theme.highlight
                selectedTextColor: Theme.fg
                // Everything in the source is escaped (source_lines/text.rs); the wrapped lines
                // hang two characters in.
                text: `<div dir="ltr" style="white-space:pre-wrap; line-height:${root.lineHeight}px; margin-left:${root.hang}px; text-indent:-${root.hang}px">${row.html}</div>`
                onTextChanged: if (root.range) row.mark()
                Accessible.role: Accessible.StaticText
                Accessible.name: getText(0, length)
            }
            Loader {
                active: row.foldLines > 0
                visible: active
                Layout.topMargin: 2
                Layout.bottomMargin: 2
                sourceComponent: Button {
                    size: "sm"
                    variant: "tonal"
                    icon.name: "chevron-right"
                    text: qsTr("Show %1 more lines of base64 · %2").arg(Format.exactCount(row.foldLines)).arg(Format.size(row.foldBytes))
                    onClicked: root.lines.unfold(row.index)
                }
            }
            Item { visible: row.foldLines > 0; Layout.fillWidth: true }
        }

        T.ScrollBar.vertical: ScrollBar { scrolling: scroller.scrolling }
        T.ScrollBar.horizontal: ScrollBar { scrolling: scroller.scrolling }
    }
    readonly property int gutter: narrow ? 40 : 56
    readonly property int hang: wrap ? Math.round(2 * digit.advanceWidth) : 0
    WheelScroller {
        id: scroller
        anchors.fill: parent
        flickable: view
    }
    FocusRing { anchors.fill: parent; anchors.margins: 2; visible: root.visualFocus; radius: Theme.radiusSm }

    Menu {
        id: menu
        MenuItem { text: qsTr("Copy"); icon.name: "copy"; kbd: "Ctrl C"; enabled: root.hasSelection; onTriggered: root.copy() }
        MenuItem { text: qsTr("Select all"); kbd: "Ctrl A"; onTriggered: root.selectAll() }
    }
}
