import QtQuick
import QtQuick.Layouts
import Mailbox
import Mailbox.Ui

// Setup step 3 and an hours page (artboards BookAppSetupHours, BookAppSetupHoursPick): the time
// zone, each day's hours as times picked from 15-minute lists (never typed, so a time is never
// wrong), and the dates with other hours. `schedule` is { id, name, timezone, weekly, overrides };
// a change emits `edited(schedule)`.
ColumnLayout {
    id: root
    objectName: "bookingHoursStep"
    property var schedule: ({ weekly: [[], [], [], [], [], [], []], overrides: {}, timezone: "" })
    property string title: qsTr("Set your hours")
    property string lede: qsTr("When people can book you. Mailbox used weekdays, 9 AM to 5 PM.")
    signal edited(var schedule)
    spacing: 0

    readonly property var weekly: schedule.weekly ?? []
    // Every time button takes the width of the widest time on the page, and every date the width
    // of the widest date, so the starts, the ends and the remove buttons line up from day to day.
    // A hidden button measures the widest time.
    FontMetrics { id: timeFont; font.family: Theme.text.labelSm.font.family; font.pixelSize: Theme.text.labelSm.font.pixelSize; font.weight: Theme.text.labelSm.font.weight }
    FontMetrics { id: dateFont; font.family: Theme.text.label.font.family; font.pixelSize: Theme.text.label.font.pixelSize; font.weight: Theme.text.label.font.weight }
    function widest(texts, metrics) { return texts.reduce((w, t) => metrics.advanceWidth(t) > metrics.advanceWidth(w) ? t : w, "") }
    readonly property var times: BookingKit.core("hours.weekTimes", { weekly: weekly }).map(m => BookingKit.clock(m))
    function dateText(day) { return Format.locale.toString(new Date(day + "T12:00:00"), "ddd, MMM d") }
    Button { id: widestTime; visible: false; size: "sm"; variant: "tonal"; text: root.widest(root.times, timeFont) }
    readonly property real timeWidth: widestTime.implicitWidth
    readonly property real dateWidth: Math.ceil(dateFont.advanceWidth(widest(Object.keys(schedule.overrides ?? {}).map(dateText), dateFont)))

    function setWeekly(week) {
        root.edited(BookingKit.core("hours.setWeekly", { schedule: schedule, weekly: week }))
    }
    function copyWeek() { return BookingKit.core("hours.copyWeek", { weekly: weekly }) }
    // The zone as the artboard names it: "Berlin" with "UTC+1".
    function zoneName(zone) { return BookingKit.core("zone.name", { zone: zone ?? "" }) }
    function zoneOffset(zone) {
        return BookingKit.core("zone.offset", { zone: zone ?? "", computerZone: Booking.zone, minutes: -new Date().getTimezoneOffset() })
    }

    Label { style: Theme.text.subtitle; text: root.title; Accessible.role: Accessible.Heading }
    BalancedLabel {
        Layout.topMargin: 4
        horizontalAlignment: Text.AlignLeft
        maximumWidth: 320
        style: Theme.text.row
        lineHeight: Theme.px(20)
        color: Theme.fgMuted
        text: root.lede
    }
    // .bk-tz: the zone from this computer.
    RowLayout {
        Layout.topMargin: 20
        spacing: 10
        Label { style: Theme.text.label; text: qsTr("Time zone") }
        Select {
            objectName: "bookingZone"
            variant: "inline"
            label: qsTr("Time zone")
            options: [{ value: Booking.zone, label: root.zoneName(Booking.zone), hint: root.zoneOffset(Booking.zone) }]
                .concat(root.schedule.timezone && root.schedule.timezone !== Booking.zone ? [{ value: root.schedule.timezone, label: root.zoneName(root.schedule.timezone) }] : [])
            value: root.schedule.timezone || Booking.zone
            onActivated: v => root.edited(BookingKit.core("hours.setTimezone", { schedule: root.schedule, timezone: v }))
        }
        Label { style: Theme.text.caption; color: Theme.fgSubtle; text: root.schedule.timezone === Booking.zone ? qsTr("From this computer") : "" }
    }
    // .bk-week: a line above, a line under each day.
    Separator { Layout.fillWidth: true; Layout.topMargin: 16 }
    Repeater {
        model: BookingKit.weekOrder
        delegate: ColumnLayout {
            id: day
            required property int modelData
            readonly property var ranges: root.weekly[modelData] ?? []
            Layout.fillWidth: true
            spacing: 0
            // .bk-day: 44 px with its line under it.
            RowLayout {
                Layout.fillWidth: true
                Layout.minimumHeight: 43
                spacing: 8
                Label {
                    Layout.preferredWidth: 44
                    style: Theme.text.label
                    lineHeight: Theme.px(18)
                    color: day.ranges.length ? Theme.fg : Theme.fgMuted
                    text: BookingKit.dayShort[day.modelData]
                }
                ColumnLayout {
                    Layout.topMargin: 6
                    Layout.bottomMargin: 6
                    spacing: 4
                    Label {
                        visible: day.ranges.length === 0
                        style: Theme.text.row
                        color: Theme.fgSubtle
                        text: qsTr("Unavailable")
                    }
                    Repeater {
                        model: day.ranges.length
                        delegate: RowLayout {
                            id: range
                            required property int index
                            readonly property var value: day.ranges[index] ?? [540, 1020]
                            spacing: 6
                            TimeButton { dayIndex: day.modelData; rangeIndex: range.index; edge: "start"; minutes: range.value[0]; other: range.value[1] }
                            Label { style: Theme.text.row; color: Theme.fgSubtle; text: "–" }
                            TimeButton { dayIndex: day.modelData; rangeIndex: range.index; edge: "end"; minutes: range.value[1]; other: range.value[0] }
                            IconButton {
                                objectName: "bookingRemoveRange"
                                Layout.leftMargin: 2
                                size: "sm"
                                icon.name: "x"
                                text: qsTr("Remove %1 on %2").arg(BookingKit.range(range.value[0], range.value[1])).arg(BookingKit.dayLongNames[day.modelData])
                                onClicked: root.setWeekly(BookingKit.core("hours.weekRemoveRange", { weekly: root.weekly, day: day.modelData, index: range.index }))
                            }
                        }
                    }
                }
                Item { Layout.fillWidth: true }
                IconButton {
                    objectName: "bookingAddRange"
                    Layout.alignment: Qt.AlignTop
                    Layout.topMargin: 8
                    size: "sm"
                    icon.name: "plus"
                    text: qsTr("Add hours on %1").arg(BookingKit.dayLongNames[day.modelData])
                    onClicked: root.setWeekly(BookingKit.core("hours.weekAddRange", { weekly: root.weekly, day: day.modelData }))
                }
            }
            Separator { Layout.fillWidth: true }
        }
    }

    // .bk-ovr: dates with other hours.
    RowLayout {
        Layout.fillWidth: true
        Layout.topMargin: 20
        spacing: 8
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Label { style: Theme.text.label; lineHeight: Theme.px(18); text: qsTr("Dates with other hours") }
            Label {
                visible: Object.keys(root.schedule.overrides ?? {}).length === 0
                style: Theme.text.caption
                color: Theme.fgSubtle
                text: qsTr("Holidays and days off. Add them now or later.")
            }
        }
        Button {
            id: addDate
            objectName: "bookingAddDate"
            variant: "ghost"
            size: "sm"
            icon.name: "plus"
            text: qsTr("Add a date")
            onClicked: {
                datePicker.active = true
                datePicker.item.open()
            }
        }
    }
    Repeater {
        model: Object.keys(root.schedule.overrides ?? {}).sort()
        delegate: Rectangle {
            id: ovr
            required property string modelData
            readonly property var ranges: root.schedule.overrides[modelData]
            Layout.fillWidth: true
            Layout.topMargin: 6
            implicitHeight: 36
            radius: Theme.radiusMd
            color: Theme.surfaceSelected
            RowLayout {
                anchors { fill: parent; leftMargin: 12; rightMargin: 4 }
                spacing: 10
                Label { Layout.preferredWidth: root.dateWidth; style: Theme.text.label; text: root.dateText(ovr.modelData) }
                Label {
                    Layout.fillWidth: true
                    style: Theme.text.control
                    color: Theme.fgMuted
                    text: ovr.ranges.length ? ovr.ranges.map(r => BookingKit.range(r[0], r[1])).join(", ") : qsTr("Unavailable")
                }
                IconButton {
                    size: "sm"
                    icon.name: "x"
                    text: qsTr("Remove %1").arg(root.dateText(ovr.modelData))
                    onClicked: root.edited(BookingKit.core("hours.overrideRemove", { schedule: root.schedule, date: ovr.modelData }))
                }
            }
        }
    }
    // A date off: the day picked here is unavailable. Made while it shows: a popup makes its
    // content when it is made.
    Loader {
        id: datePicker
        active: false
        sourceComponent: DateTimePicker {
            anchor: addDate
            objectName: "bookingDatePicker"
            label: qsTr("Add a date")
            dateOnly: true
            now: BookingKit.today
            confirmText: qsTr("Add")
            showSendSummary: false
            onAccepted: date => root.edited(BookingKit.core("hours.overrideAdd", { schedule: root.schedule, date: Qt.formatDate(date, "yyyy-MM-dd") }))
            onClosed: Qt.callLater(() => datePicker.active = false)
        }
    }

    // .bk-time: a time picked from a list of every 15 minutes, 6 AM to 10 PM (a tonal Button and
    // the kit Listbox, made while it shows); the times that would end before the start (or start
    // after the end) are off. .bk-timepick: 132 × 244 px, rows snapped to the top with the chosen
    // time fourth; the button stays pressed while its list is open.
    component TimeButton: Button {
        id: time
        required property int dayIndex
        required property int rangeIndex
        required property string edge
        required property int minutes
        required property int other
        readonly property var choices: BookingKit.core("hours.timeOptions", { edge: edge, other: other })
        property int pendingMinutes: -1
        objectName: edge === "start" ? "bookingStartTime" : "bookingEndTime"
        Layout.preferredWidth: root.timeWidth
        size: "sm"
        variant: "tonal"
        text: BookingKit.clock(minutes)
        down: list.item?.visible || pressed
        Accessible.role: Accessible.ComboBox
        Accessible.name: (edge === "start" ? qsTr("Start on %1, %2") : qsTr("End on %1, %2")).arg(BookingKit.dayLongNames[dayIndex]).arg(BookingKit.clock(minutes))
        onClicked: {
            if (list.item?.visible) return list.item.close()
            list.active = true
            list.item.open()
        }
        Timer { id: closeList; interval: 0; onTriggered: list.active = false }
        Loader {
            id: list
            active: false
            sourceComponent: Listbox {
                objectName: "bookingTimeList"
                parent: time
                y: time.height + 4
                width: 132
                maximumHeight: 244
                label: time.Accessible.name
                value: time.minutes
                onAboutToShow: contentItem.positionViewAtIndex(Math.max(0, currentIndex - 3), ListView.Beginning)
                onClosed: {
                    closeList.restart()
                    const chosenMinutes = time.pendingMinutes
                    time.pendingMinutes = -1
                    if (chosenMinutes < 0) return
                    time.forceActiveFocus(Qt.PopupFocusReason)
                    root.setWeekly(BookingKit.core("hours.weekSetTime", { weekly: root.weekly, day: time.dayIndex, index: time.rangeIndex, edge: time.edge, minutes: chosenMinutes }))
                }
                options: time.choices.map(o => ({
                    value: o.value,
                    label: BookingKit.clock(o.value),
                    disabled: o.disabled,
                    reason: time.edge === "start" ? qsTr("Starts before the end") : qsTr("Ends after the start")
                }))
                onChosen: v => { time.pendingMinutes = v }
                onDismissed: time.forceActiveFocus(Qt.PopupFocusReason)
            }
        }
    }
}
