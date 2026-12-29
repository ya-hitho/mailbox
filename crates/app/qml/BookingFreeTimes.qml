import QtQuick
import QtQuick.Layouts
import Mailbox
import Mailbox.Ui

// "How Mailbox finds your free times" (artboard BookAppSetupCalendars): one day, each account's
// busy times from this computer's calendars, merged into one "Free to book" bar. Turning a
// calendar off fades its busy times out, and its time opens up (nothing slides). Times are
// placed along the day, as the calendar grid places events.
Surface {
    id: root
    level: Theme.shadow.card
    radius: Theme.radiusLg
    color: Theme.surfaceCard
    // The setup's calendars and its weekly hours (index 0 is Sunday).
    property var choices: []
    property var weekly: []
    implicitHeight: column.implicitHeight + 38
    // The drawing column of the setup's grid (880 − 360 − 48), never narrower than the week.
    implicitWidth: 472
    Layout.minimumWidth: 352

    // The day shown: the first day with hours from today on.
    property date day: firstDay()
    function firstDay() {
        const day = BookingKit.core("free.firstDay", { today: Qt.formatDate(BookingKit.today, "yyyy-MM-dd"), weekly: root.weekly })
        return new Date(day + "T12:00:00")
    }
    function shift(by) {
        const day = BookingKit.core("free.shiftDay", { day: Qt.formatDate(root.day, "yyyy-MM-dd"), weekly: root.weekly, by: by })
        root.day = new Date(day + "T12:00:00")
    }

    // [{ account, remoteId, start, end }] of the day, from this computer's calendars.
    property var busy: []
    BookingCall { id: read; onDone: answer => root.busy = answer ?? [] }
    onDayChanged: load()
    Component.onCompleted: load()
    function load() { read.run("busy", { date: Qt.formatDate(day, "yyyy-MM-dd") }) }

    readonly property var dayPlan: BookingKit.core("free.plan", {
        day: Qt.formatDate(day, "yyyy-MM-dd"), weekly: weekly, busy: busy, choices: choices
    })
    readonly property var hours: dayPlan.hours
    readonly property int hoursStart: dayPlan.hoursStart
    readonly property int hoursEnd: dayPlan.hoursEnd
    // The axis: an hour before the hours to an hour after.
    readonly property int from: dayPlan.from
    readonly property int to: dayPlan.to
    function pct(m) { return Math.max(0, Math.min(1, (m - from) / Math.max(1, to - from))) }

    function checked(b) { return BookingKit.core("free.checked", { b: b, choices: root.choices }) }
    function listed(b) { return BookingKit.core("free.listed", { b: b, choices: root.choices }) }
    readonly property var accounts: BookingKit.core("free.accounts", { accounts: BookingKit.accounts, choices: root.choices })
    // The free time as pieces between every busy edge, so a calendar turned on or off fades only
    // its own pieces. A free stretch shorter than 30 min is not bookable.
    readonly property var pieces: dayPlan.pieces
    readonly property var stretches: dayPlan.stretches
    readonly property int freeMinutes: dayPlan.freeMinutes
    readonly property int hourMinutes: dayPlan.hourMinutes
    function hoursText(m) { return BookingKit.core("free.hoursText", { minutes: m }) }

    ColumnLayout {
        id: column
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 20 }
        spacing: 0
        RowLayout {
            Layout.fillWidth: true
            Layout.bottomMargin: 14
            spacing: 6
            Label { style: Theme.text.label; lineHeight: Theme.px(20); text: Format.locale.toString(root.day, "dddd, MMMM d") }
            IconButton { objectName: "bookingFreeDayBefore"; size: "sm"; icon.name: "chevron-left"; text: qsTr("Day before"); onClicked: root.shift(-1) }
            IconButton { objectName: "bookingFreeNextDay"; size: "sm"; icon.name: "chevron-right"; text: qsTr("Next day"); onClicked: root.shift(1) }
            Label {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignRight
                elide: Text.ElideRight
                style: Theme.text.caption
                color: Theme.fgSubtle
                text: qsTr("Your hours: %1").arg(root.hours.length ? BookingKit.range(root.hoursStart, root.hoursEnd, true) : qsTr("none"))
            }
        }
        // .fv__axis: every two hours, over the tracks (margin-left 104).
        Item {
            id: axis
            Layout.fillWidth: true
            Layout.leftMargin: 104
            Layout.bottomMargin: 4
            implicitHeight: 16
            Repeater {
                model: {
                    const out = []
                    for (let m = root.from; m <= root.to; m += 120) out.push(m)
                    return out
                }
                delegate: Label {
                    required property int modelData
                    required property int index
                    style: Theme.text.axis
                    color: Theme.fgSubtle
                    text: BookingKit.clock(modelData, true)
                    x: {
                        const at = axis.width * root.pct(modelData)
                        return index === 0 ? at : at + width > axis.width ? at - width : at - width / 2
                    }
                }
            }
        }
        Repeater {
            model: root.accounts
            // .fv__row: an account's mark and name, its track with the busy times.
            delegate: RowLayout {
                id: row
                required property var modelData
                readonly property var account: modelData
                readonly property var blocks: BookingKit.core("free.blocks", { busy: root.busy, account: modelData.id, choices: root.choices })
                Layout.fillWidth: true
                Layout.preferredHeight: 34
                spacing: 12
                // A fixed 92 px column (ADR 0003: min = preferred = max).
                RowLayout {
                    Layout.preferredWidth: 92
                    Layout.minimumWidth: 92
                    Layout.maximumWidth: 92
                    spacing: 7
                    AccountMark { tone: row.modelData.tone }
                    Label { Layout.fillWidth: true; style: Theme.text.caption; color: Theme.fgMuted; elide: Text.ElideRight; text: row.modelData.name }
                }
                Rectangle {
                    id: lane
                    Layout.fillWidth: true
                    implicitHeight: 22
                    radius: 5
                    color: BookingKit.well
                    // The hours' edges.
                    Repeater {
                        model: [root.hoursStart, root.hoursEnd]
                        delegate: Rectangle {
                            required property int modelData
                            x: lane.width * root.pct(modelData); width: 1; height: lane.height
                            color: Theme.controlOff
                        }
                    }
                    Repeater {
                        model: row.blocks
                        delegate: Rectangle {
                            required property var modelData
                            readonly property var calendar: row.account.calendars.find(c => c.remoteId === modelData.remoteId) ?? null
                            x: lane.width * root.pct(modelData.start)
                            width: Math.max(2, lane.width * (root.pct(modelData.end) - root.pct(modelData.start)))
                            y: 4; height: lane.height - 8
                            radius: 3
                            visible: modelData.end > root.from && modelData.start < root.to
                            color: BookingKit.barOf(row.account, calendar)
                            opacity: root.checked(modelData) ? 1 : 0
                            Behavior on opacity { NumberAnimation { duration: Math.max(Theme.duration.exit, Theme.duration.base * Theme.motionScale) } }
                        }
                    }
                }
            }
        }
        // .fv__merge: a line under the tracks.
        RowLayout {
            Layout.fillWidth: true
            Layout.preferredHeight: 14
            spacing: 12
            Item { Layout.preferredWidth: 92; Layout.minimumWidth: 92; Layout.maximumWidth: 92 }
            Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.lineStrong }
        }
        // .fv__row--free: "Free to book" and the free pieces.
        RowLayout {
            Layout.fillWidth: true
            Layout.preferredHeight: 30
            spacing: 12
            Label { Layout.preferredWidth: 92; Layout.minimumWidth: 92; Layout.maximumWidth: 92; style: Theme.text.labelSm; color: Theme.fg; text: qsTr("Free to book") }
            Item {
                id: freeTrack
                Layout.fillWidth: true
                implicitHeight: 24
                Repeater {
                    model: root.pieces
                    delegate: Item {
                        required property var modelData
                        x: freeTrack.width * root.pct(modelData.a)
                        width: freeTrack.width * (root.pct(modelData.b) - root.pct(modelData.a))
                        height: freeTrack.height
                        clip: true
                        opacity: modelData.busy ? 0 : 1
                        Behavior on opacity { NumberAnimation { duration: Math.max(Theme.duration.exit, Theme.duration.base * Theme.motionScale) } }
                        // A joined side drops its border and corners: the free time reads as one box.
                        Rectangle {
                            x: parent.modelData.joinLeft ? -6 : 0
                            width: parent.width + (parent.modelData.joinLeft ? 6 : 0) + (parent.modelData.joinRight ? 6 : 0)
                            height: parent.height
                            radius: 5
                            color: Theme.surfaceSelected
                            border.width: 1
                            border.color: Theme.controlOff
                        }
                    }
                }
            }
        }
        // .fv__labels: where each free stretch starts; a start too close to the one before shows
        // no label, so no two labels touch.
        Item {
            id: starts
            Layout.fillWidth: true
            Layout.leftMargin: 104
            Layout.topMargin: 4
            implicitHeight: 16
            StyleMetrics { id: widest; style: Theme.text.axis; font.weight: Font.Medium; text: BookingKit.clock(750, true) }
            Repeater {
                model: {
                    const out = []
                    for (const s of root.stretches.filter(s => s[1] - s[0] >= 30)) {
                        const last = out[out.length - 1]
                        if (!last || (root.pct(s[0]) - root.pct(last[0])) * starts.width >= widest.advanceWidth + 8) out.push(s)
                    }
                    return out
                }
                delegate: Label {
                    required property var modelData
                    x: parent.width * root.pct(modelData[0])
                    style: Theme.text.axis
                    font.weight: Font.Medium
                    color: Theme.fgMuted
                    text: BookingKit.clock(modelData[0], true)
                }
            }
        }
        BalancedLabel {
            Layout.topMargin: 12
            horizontalAlignment: Text.AlignLeft
            maximumWidth: 440
            style: Theme.text.caption
            color: Theme.fgMuted
            text: root.hours.length
                ? qsTr("%1 of %2 hours free on this day. Turn a calendar off, and its busy times open up.").arg(root.hoursText(root.freeMinutes)).arg(root.hoursText(root.hourMinutes))
                : qsTr("No hours on this day.")
        }
    }
}
