import QtQuick
import Mailbox
import Mailbox.Ui
import "../../../ui/tests/support"

// The Month view shows the Umm al-Qura Hijri day beside each Gregorian day number.
Item {
    id: test
    readonly property bool busy: driver.busy

    function check(ok, what) { if (!ok) console.error("FAIL: " + what) }
    function find(item, match) {
        if (!item) return null
        if (match(item)) return item
        for (const child of item.children) {
            const found = find(child, match)
            if (found) return found
        }
        return null
    }
    function dayNumber(y, m, d) { return Date.UTC(y, m, d) / 86400000 }
    function hijri(dayNumber) {
        return find(month, item => item.objectName === "monthHijri_" + dayNumber)?.text ?? null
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

    StepDriver {
        id: driver
        interval: 30
        timeout: 5000
        steps: [
            {
                what: "the month cells carry the Umm al-Qura Hijri day",
                until: () => test.hijri(test.dayNumber(2026, 10, 12)) !== null,
                then: () => {
                    test.check(test.hijri(test.dayNumber(2026, 9, 26)) === "15", "26 Oct is 15 Jumada al-Awwal")
                    test.check(test.hijri(test.dayNumber(2026, 10, 10)) === "30", "10 Nov is 30 Jumada al-Awwal")
                    test.check(test.hijri(test.dayNumber(2026, 10, 11)) === "1", "11 Nov is 1 Jumada al-Thani")
                    test.check(test.hijri(test.dayNumber(2026, 10, 12)) === "2", "12 Nov is 2 Jumada al-Thani")
                }
            }
        ]
    }
}
