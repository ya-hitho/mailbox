pragma Singleton
import QtQuick
import Mailbox.Ui

// Dates and sizes as people read them in mail: Format.mailTime(seconds), Format.size(bytes).
// Local time zone, and `locale` (the system locale unless set).
QtObject {
    // Captures and tests set en_GB: a 24-hour clock and day-month dates, as the approved screens.
    property var locale: Qt.locale()
    // A fixed "now" (ms) for the demo and captures; null uses the clock.
    property var now: null

    property bool relativeTimestamps: true
    property double clockMs: Date.now()
    readonly property Timer clock: Timer {
        interval: 60000
        repeat: true
        running: Format.now === null
        onTriggered: Format.clockMs = Date.now()
    }

    function displayTime(seconds) {
        const reference = now ?? clockMs
        return relativeTimestamps
            ? RelativeTime.format(seconds, Math.floor(reference / 1000), locale.name)
            : mailTime(seconds, reference)
    }

    function exactTime(seconds) {
        const date = new Date(seconds * 1000)
        const time = locale.timeFormat(Locale.LongFormat).replace(/t+/g, "").trim()
        return locale.toString(date, locale.dateFormat(Locale.LongFormat) + " " + time + " ttt")
    }

    // A Unix time (seconds) as a list row shows it (reading.md "Row dates"): today the time
    // ("09:41"), 1–6 days ago the weekday ("Mon"), 7 days or more this year the month and day
    // ("Nov 5"), another year with the year ("Nov 2, 2025"). `now` (ms) defaults to `Format.now`,
    // then to the clock.
    function mailTime(seconds, now) {
        const date = new Date(seconds * 1000)
        const today = new Date(now ?? this.now ?? Date.now())
        const days = Math.round((startOfDay(today) - startOfDay(date)) / 86400000)
        if (days <= 0)
            return date.toLocaleTimeString(locale, Locale.ShortFormat)
        if (days <= 6)
            return locale.dayName(date.getDay(), Locale.ShortFormat)
        return monthDay(date, date.getFullYear() !== today.getFullYear())
    }

    // "Nov 5" or "Nov 2, 2025", with the locale's month names. English reads month first in
    // every region (the approved screens, en_GB); other languages follow their long date's order.
    function monthDay(date, withYear) {
        const long = locale.dateFormat(Locale.LongFormat).replace(/d{3,}/g, "")
        const dayFirst = !locale.name.startsWith("en") && long.indexOf("d") >= 0 && long.indexOf("d") < long.indexOf("M")
        const format = dayFirst ? (withYear ? "d MMM yyyy" : "d MMM") : (withYear ? "MMM d, yyyy" : "MMM d")
        return locale.toString(date, format)
    }

    // A link as a tooltip shows it: in full up to 90 characters; longer ones (tracking links)
    // keep their first and last 40, with "…" between (as Geary).
    function link(url) {
        const text = url.toString()
        return text.length < 90 ? text : text.slice(0, 40) + "…" + text.slice(-40)
    }

    // A file name as a left-to-right row shows it. An Arabic or Hebrew name reads right to left
    // in its own isolate, and its extension stays on the right: "ملاحظات.txt", never
    // "txt.ملاحظات". Other names are as they are.
    function fileName(name) {
        const text = String(name ?? "")
        if (!/[\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufeff]/.test(text)) return text
        const dot = text.lastIndexOf(".")
        const base = dot > 0 ? text.slice(0, dot) : text
        return "\u200e\u2068" + base + "\u2069" + (dot > 0 ? text.slice(dot) : "")
    }

    // A local path as a `file:` URL, and back. A Windows path (`C:\x\a b.png`) becomes
    // `file:///C:/x/a%20b.png`; a plain "file://" + path breaks on a drive letter and escapes.
    function fileUrl(path) {
        let text = String(path)
        if (/^[A-Za-z]:[\\/]/.test(text)) text = "/" + text.replace(/\\/g, "/")
        return "file://" + text.split("/").map(p => encodeURIComponent(p).replace(/%3A/g, ":")).join("/")
    }
    function filePath(url) {
        const path = decodeURIComponent(String(url).replace(/^file:\/\//, ""))
        return /^\/[A-Za-z]:/.test(path) ? path.slice(1) : path
    }

    // A file size as "84 KB" (1 KB = 1024 bytes), with a no-break space before the unit.
    function size(bytes) {
        const units = ["B", "KB", "MB", "GB"]
        let value = bytes
        let unit = 0
        while (value >= 1024 && unit < units.length - 1) {
            value /= 1024
            unit += 1
        }
        const shown = unit === 0 || value >= 10 ? Math.round(value) : Math.round(value * 10) / 10
        return locale.toString(shown, "f", shown % 1 === 0 ? 0 : 1) + "\u00a0" + units[unit]
    }

    // A count in a small space, as the sidebar shows it: exact up to 999, then in thousands and
    // millions, rounded down, with "+" when it was rounded: "1k", "1.2k+", "14k+", "1.2M+".
    function count(n) {
        if (n < 1000) return String(n)
        const unit = n < 1000000 ? 1000 : 1000000
        const step = n < 10 * unit ? unit / 10 : unit
        return Math.floor(n / step) * step / unit + (unit === 1000 ? "k" : "M") + (n % step > 0 ? "+" : "")
    }
    // The exact count, for the words beside a short one: "14,321".
    function exactCount(n) {
        return Number(n).toLocaleString(locale, "f", 0)
    }

    // An event's length as the event form shows it: "45 min", "1 hr", "1 hr 30 min".
    function eventLength(minutes) {
        const hours = Math.floor(minutes / 60), rest = minutes % 60
        if (hours === 0) return qsTr("%1 min").arg(rest)
        return rest === 0 ? qsTr("%1 hr").arg(hours) : qsTr("%1 hr %2 min").arg(hours).arg(rest)
    }

    // A certificate's date (`YYYY-MM-DD`) as the trust cards show it: "18 Nov 2026"; "" for
    // none (artboards SetupProton, FixBridgeCert).
    function certificateDate(text) {
        const parts = /^(\d{4})-(\d{2})-(\d{2})$/.exec(text ?? "")
        return parts ? locale.toString(new Date(+parts[1], +parts[2] - 1, +parts[3]), "d MMM yyyy") : ""
    }

    // A SHA-256 fingerprint (64 hex digits) as four lines of eight pairs: "B4:2E:91:…".
    function fingerprint(hex) {
        const pairs = String(hex).toUpperCase().match(/../g) ?? []
        const lines = []
        for (let i = 0; i < pairs.length; i += 8) lines.push(pairs.slice(i, i + 8).join(":"))
        return lines.join("\n")
    }

    // A send time to come (Send later), `seconds` after the epoch. `short`, for a list row and a
    // menu: "15:00" today, "Thu 08:00" in the next six days, else "Dec 12". Else words for a
    // sentence: "today at 15:00", "tomorrow at 08:00", "on Monday at 08:00", "on Dec 12 at 08:00".
    // `now` (ms) defaults to the clock, not to `Format.now`: the engine sends at wall time.
    function sendTime(seconds, short, now) {
        const date = new Date(seconds * 1000)
        const today = new Date(now ?? Date.now())
        const days = Math.round((startOfDay(date) - startOfDay(today)) / 86400000)
        const time = date.toLocaleTimeString(locale, Locale.ShortFormat)
        if (short)
            return days <= 0 ? time : days <= 6 ? locale.dayName(date.getDay(), Locale.ShortFormat) + " " + time
                : monthDay(date, date.getFullYear() !== today.getFullYear())
        return days <= 0 ? qsTr("today at %1").arg(time)
            : days === 1 ? qsTr("tomorrow at %1").arg(time)
            : days <= 6 ? qsTr("on %1 at %2").arg(locale.dayName(date.getDay(), Locale.LongFormat)).arg(time)
            : qsTr("on %1 at %2").arg(monthDay(date, date.getFullYear() !== today.getFullYear())).arg(time)
    }

    function startOfDay(date) {
        return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime()
    }

    // Umm al-Qura month lengths for 1300–1600 AH, twelve bits a year from Muharram:
    // "1" is a 30-day month, "0" a 29-day month. Matches CLDR's islamic-umalqura data.
    readonly property string hijriMonths:
        "101010101010110101010100111011001001011011010100011011101010" + // 1300–1304
        "001101101100101010101101010101010101011010101001011110010010" + // 1305–1309
        "101110101001010111010100101011011010010101011100110100101101" + // 1310–1314
        "011010010101011101001010101101010100101101101010010110101101" + // 1315–1319
        "010010101110101001001111010100010111011010001011011010100101" + // 1320–1324
        "101011010101001011010110100101011011010010011101101001001101" + // 1325–1329
        "110100100110110110010101010110101100100110110110001010111010" + // 1330–1334
        "101001011011010100101011101010010101011011001010101011101001" + // 1335–1339
        "001011110100100101110110001010110110100101010110101011001010" + // 1340–1344
        "101110100100101111010010010111011001001011011100100101101101" + // 1345–1349
        "010101001101101010100101101101010010101110100101010110110100" + // 1350–1354
        "100110110110010101010111001010010111010101001011011010100011" + // 1355–1359
        "011101010010101101100101010101101010101010101011010100101011" + // 1360–1364
        "110010010101110101001010110110100101010111001010101011010110" + // 1365–1369
        "100101010111010010101011100101001011101010100101101101010010" + // 1370–1374
        "101101101010010101110101001001110110100010110111010001011011" + // 1375–1379
        "010101010101010110101001010110110100100111011010010011011101" + // 1380–1384
        "001001101110100100110110101010101010110101010100110110110010" + // 1385–1389
        "010111010101001011011010100101011011010010101011101001010101" + // 1390–1394
        "101101001001101101100100101101110001010110110100101010110101" + // 1395–1399
        "101001010101110100100101111010010010111011001001011011010100" + // 1400–1404
        "101011101001100101101011010010101011101010010011110101001001" + // 1405–1409
        "110110100100110110110010101010111001010010111010101001011011" + // 1410–1414
        "010100101011101010010101101100101010101101010101010101011100" + // 1415–1419
        "010010111101001000111101100100011101101010010101101101001010" + // 1420–1424
        "101101011010010101101101001010110110100100111011010010011011" + // 1425–1429
        "011001010101011010101001011101010100101101101010010101101100" + // 1430–1434
        "101010101101010101010101101100101001101110010010101110101001" + // 1435–1439
        "010111010100101011011010010101011010101010101011010110010101" + // 1440–1444
        "011101001001011101100100101110101010010110110101001010110110" + // 1445–1449
        "101001010110111001001101101100100101101101010010101101101010" + // 1450–1454
        "010110101101001010101110100100101111010010010111011001001011" + // 1455–1459
        "011010100101011010101100101011010110010101011101010010011101" + // 1460–1464
        "101001001101110100010110110110010101010110101010010110110101" + // 1465–1469
        "001011011010100101011011010010101101010110010101011011001010" + // 1470–1474
        "011011100100101011101010010011110101001010110110100101010110" + // 1475–1479
        "101010101010101101010100101111010010010111011001001011101010" + // 1480–1484
        "100101101101010010101101101010010101101101001010101110100101" + // 1485–1489
        "010110110010100110110101010011010110101010010111010101000111" + // 1490–1494
        "011010010011011101001001101101010101010101101010101001101011" + // 1495–1499
        "010100101011101010001011110101000110110110100011010111001010" + // 1500–1504
        "101011010110010011011011001001101011100101001011101010100101" + // 1505–1509
        "101101010010101101101001010101110101000101110110100010110111" + // 1510–1514
        "001001011011010100101011010101100101010110110100100111011010" + // 1515–1519
        "010011101101000101101101100010110110101010100110110101010010" + // 1520–1524
        "110110101001010111010100101011011010100101011011010010101011" + // 1525–1529
        "011001010011011100101001011101100010101110101001010110110010" + // 1530–1534
        "101010110101010101010101101100100101110110010010111011001001" + // 1535–1539
        "011011010010101011101001010101101011010010101011101001010101" + // 1540–1544
        "110100101001110101010100110110101010100110110101010010111010" + // 1545–1549
        "101000111011010010011011101001001101101010101010101011010101" + // 1550–1554
        "001011011010100101011101010001011110101000101110110010011010" + // 1555–1559
        "110101010101011010110010011010111001010010111010101001011101" + // 1560–1564
        "010100101101101010010101101101010010101110101000101110110100" + // 1565–1569
        "010110111001001011011010100101011010101101001010110110100100" + // 1570–1574
        "111011010001011011101000101101101010010101101101010100110101" + // 1575–1579
        "011010010101110101001010110110101000110111010100011011011010" + // 1580–1584
        "010101011011001010011101011000101011101100010101101101001010" + // 1585–1589
        "101110010101010110101010101010101110100100101110110010001111" + // 1590–1594
        "010100100111011010010101011010101010101011010110010101011101" + // 1595–1599
        "001010011101" // 1600–1600
    readonly property real hijriEpochDay: Date.UTC(1882, 10, 12) / 86400000
    function hijriStarts() {
        const starts = [0]
        let total = 0
        for (let y = 0; y < hijriMonths.length / 12; ++y) {
            for (let m = 0; m < 12; ++m)
                total += 29 + (hijriMonths.charCodeAt(y * 12 + m) === 49 ? 1 : 0)
            starts.push(total)
        }
        return starts
    }
    readonly property var hijriYearStarts: hijriStarts()
    // A Gregorian date's Umm al-Qura Hijri date: { year, month, day }, month 1–12.
    // Outside 1300–1600 AH (1882–2174), the tabular civil Hijri calendar.
    function hijri(date) {
        const starts = hijriYearStarts
        const day = Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / 86400000
        if (!Number.isFinite(day)) return { year: 0, month: 0, day: 0 }
        const offset = day - hijriEpochDay
        if (offset < 0 || offset >= starts[starts.length - 1])
            return hijriCivil(date)
        let lo = 0, hi = starts.length - 1
        while (lo + 1 < hi) {
            const mid = (lo + hi) >> 1
            if (starts[mid] <= offset) lo = mid
            else hi = mid
        }
        let rest = offset - starts[lo]
        let month = 1
        for (; month <= 12; ++month) {
            const days = 29 + (hijriMonths.charCodeAt(lo * 12 + month - 1) === 49 ? 1 : 0)
            if (rest < days) break
            rest -= days
        }
        return { year: 1300 + lo, month: month, day: rest + 1 }
    }
    function hijriDay(date) { return hijri(date).day }
    // Tabular civil Hijri fallback (the Kuwaiti algorithm) for dates outside the Umm al-Qura table.
    function hijriCivil(date) {
        const jd = Math.floor(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / 86400000) + 2440588
        let l = jd - 1948440 + 10632
        const n = Math.floor((l - 1) / 10631)
        l = l - 10631 * n + 354
        const j = Math.floor((10985 - l) / 5316) * Math.floor((50 * l) / 17719)
            + Math.floor(l / 5670) * Math.floor((43 * l) / 15238)
        l = l - Math.floor((30 - j) / 15) * Math.floor((17719 * j) / 50)
            - Math.floor(j / 16) * Math.floor((15238 * j) / 43) + 29
        const month = Math.floor((24 * l) / 709)
        return { year: 30 * n + j - 30, month: month, day: l - Math.floor((709 * month) / 24) }
    }
}
