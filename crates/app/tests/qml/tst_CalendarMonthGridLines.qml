import QtQuick
import QtTest
import Mailbox
import Mailbox.Ui
import "../../../ui/tests/support"

// The Month view's grid lines stay visible while the list is between week rows, including
// when rows have been given weeks in a different order than they were made. A row's top line
// is its background above the cells; a row above that paints later must not cover it.
Item {
    id: test
    readonly property bool busy: driver.busy

    property Item track: null
    // A whole-pixel sweep: the lines come and go at fractional row positions as the list scrolls.
    readonly property var offsets: [0, -0.1, -0.2, -0.3, -0.4, -0.5, -0.6, -0.7, -0.8, -0.9]

    function check(ok, what) { if (!ok) console.error("FAIL: " + what) }
    function find(item, match) {
        if (!item) return null
        if (match(item)) return item
        for (const child of item.children) {
            const hit = find(child, match)
            if (hit) return hit
        }
        return null
    }
    CalendarPalette { id: palette }
    CalendarMonth {
        id: month
        width: 703
        height: 700
        today: new Date(2026, 10, 12, 12)
        firstDay: 1
        paletteData: palette
        Component.onCompleted: show({
            start: new Date(2026, 9, 26, 12),
            viewDate: new Date(2026, 10, 12, 12),
            data: { events: [] }
        })
    }
    TestResult { id: result }

    function rows() {
        const row = find(month, i => i.week !== undefined && i.weeks?.named === true)
        if (!row) return []
        const list = []
        for (let i = 0; i < row.weeks.rows.count; ++i) list.push(row.weeks.rows.itemAt(i))
        return list
    }
    function enoughRows() {
        const list = rows()
        return list.length === 18 && list.every(r => r && r.week >= month.anchor - month.margin
            && r.week < month.anchor + 6 + month.margin)
    }
    function scrambleRows() {
        const list = rows()
        const weeks = list.map(r => r.week).sort((a, b) => a - b)
        for (let i = 0; i < list.length; ++i) list[i].week = weeks[list.length - 1 - i]
        test.track = list[0].weeks.parent
    }
    function lineAt(image, y) {
        for (const x of [8, 80, 250, 400, 550, 660]) {
            if (!Qt.colorEqual(image.pixel(x, y), Theme.line)) return false
        }
        return true
    }
    function checkLines(offset) {
        const image = result.grabImage(month)
        const top = month.headerHeight + test.track.y
        const unit = month.unit
        const anchor = month.anchor
        for (const w of [anchor + 1, anchor + 2, anchor + 3, anchor + 4, anchor + 5]) {
            const y = top + (w - anchor) * unit
            const seen = test.lineAt(image, Math.floor(y)) || test.lineAt(image, Math.ceil(y))
            test.check(seen, "the week line at " + y + " shows while scrolling by " + offset)
        }
    }
    function gridSteps() {
        const steps = [{ what: "the month rows are prepared", until: () => test.enoughRows(),
            then: () => test.scrambleRows() }]
        for (const offset of offsets) {
            steps.push({ what: "the list is at " + offset, then: () => test.track.y = offset })
            steps.push({ what: "the grid lines show at " + offset, then: () => test.checkLines(offset) })
        }
        return steps
    }

    StepDriver {
        id: driver
        interval: 30
        timeout: 5000
        steps: test.gridSteps()
    }
}
