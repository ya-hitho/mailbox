import QtQuick
import QtQuick.Layouts
import Mailbox
import Mailbox.Ui

// "Share times" in a draft (booking.md H-4, J3; artboards BookAppComposeShare, …Inserted): it
// rises above the reply so the draft stays in view; an event type and five days of its free
// times; up to six picked. The picked times show in the draft as they are picked, each with a
// link that books that time at once (`?start=`); Insert keeps them, Cancel or Esc takes them
// out. Times are in the host's zone, and the text says which one.
Popover {
    id: root
    objectName: "bookingShareTimes"
    title: qsTr("Share times")
    cardWidth: 600
    bodyPadding: [12, 16, 4, 16]
    footPadding: [12, 12]
    // The draft: insertText, replaceText(start, end, text), caret().
    property Item editor: null
    // The path that opened it, for the usage count when the times go in.
    property string via: ""
    readonly property int most: 6

    readonly property var activeTypes: BookingKit.core("share.activeTypes", { eventTypes: BookingKit.eventTypes })
    property string eventType: BookingKit.core("share.defaultEventType", { eventTypes: BookingKit.eventTypes })
    readonly property var type: BookingKit.eventType(eventType)
    readonly property int length: type?.config.defaultDuration ?? 30
    property date first: BookingKit.today
    property var days: []
    property var picked: []
    property string error: ""
    readonly property string zone: Booking.zone
    readonly property string zoneName: String(zone).split("/").pop().replace(/_/g, " ")

    // Where the times block starts in the draft, and how long it is now.
    property int blockStart: -1
    property int blockLength: 0

    function iso(date) { return Qt.formatDate(date, "yyyy-MM-dd") }
    function shift(by) {
        const day = BookingKit.core("date.addDays", { date: iso(first), days: by })
        first = new Date(day + "T12:00:00")
    }
    function load() {
        if (!eventType) return
        error = ""
        // Two weeks: five weekdays from the first free one, past a weekend.
        const last = new Date(first.getFullYear(), first.getMonth(), first.getDate() + 13, 12)
        slots.run("slots", { eventType: eventType, from: iso(first), to: iso(last), timezone: zone })
    }
    onFirstChanged: if (opened) load()
    onEventTypeChanged: { picked = []; if (opened) load() }
    onAboutToShow: {
        picked = []
        first = BookingKit.today
        blockStart = editor ? editor.caret() : -1
        blockLength = 0
        load()
    }
    // Cancel, Esc or a click outside: the draft is as it was.
    onRejected: { picked = []; write() }
    BookingCall {
        id: slots
        // Five days with hours (weekends with none are left out), each with times an hour apart.
        onDone: answer => { root.days = BookingKit.core("share.days", { answer: answer }) }
        onFailed: text => root.error = text
    }
    function toggle(start) {
        picked = BookingKit.core("share.toggle", { picked: picked, start: start, most: most })
        write()
    }
    // "Fri, Nov 13 · 11:30 – 11:50 AM"
    function range(start) {
        const a = new Date(start), b = new Date(BookingKit.core("share.rangeEnd", { start: start, minutes: root.length }))
        return BookingKit.day(start) + " · " + BookingKit.range(BookingKit.minutesOf(a), BookingKit.minutesOf(b))
    }
    function text() {
        if (!picked.length) return ""
        const lines = picked.map(s => "- " + range(s) + ": " + type.url + "?start=" + encodeURIComponent(s))
        return "\n" + lines.join("\n") + "\n" + qsTr("Times are %1 time. None of these work? Pick another time: %2").arg(zoneName).arg(type.url) + "\n"
    }
    // The draft shows the picked times as they are picked.
    function write() {
        if (!editor || blockStart < 0) return
        const t = text()
        const plan = BookingKit.core("share.replacePlan", { blockStart: blockStart, blockLength: blockLength, text: t })
        if (!plan.write) return
        editor.replaceText(plan.start, plan.end, t)
        blockLength = plan.blockLength
    }
    submit: () => {
        if (!picked.length) return
        root.accept()
    }

    ColumnLayout {
        Layout.fillWidth: true
        spacing: 14
        // .st__bar: the event type, the zone, earlier and later days.
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Select {
                objectName: "bookingShareType"
                variant: "inline"
                label: qsTr("Event type")
                options: root.activeTypes.map(t => ({ value: t.id, label: t.title, hint: BookingKit.lengths([t.config.defaultDuration]) }))
                value: root.eventType
                onActivated: v => root.eventType = v
            }
            Item { Layout.fillWidth: true }
            RowLayout {
                spacing: 6
                Icon { name: "globe"; size: 13; color: Theme.fgMuted }
                Label {
                    style: Theme.text.caption
                    color: Theme.fgMuted
                    textFormat: Text.StyledText
                    text: qsTr("Your time: %1").arg("<span style='font-weight:500;color:" + Theme.fg + "'>" + root.zoneName + "</span>")
                }
            }
            IconButton {
                objectName: "bookingSharePrevious"
                size: "sm"; icon.name: "chevron-left"; text: qsTr("Earlier days")
                enabled: root.first > BookingKit.today
                onClicked: root.shift(-7)
            }
            IconButton {
                objectName: "bookingShareNext"
                size: "sm"; icon.name: "chevron-right"; text: qsTr("Later days")
                onClicked: root.shift(7)
            }
        }
        Label {
            visible: root.error !== ""
            Layout.fillWidth: true
            style: Theme.text.caption
            color: Theme.danger
            wrapMode: Text.WordWrap
            text: root.error
        }
        // .st__days: five columns of free times.
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            visible: root.error === ""
            Repeater {
                model: slots.busy && !root.days.length ? 5 : root.days
                delegate: ColumnLayout {
                    id: column
                    required property var modelData
                    readonly property var day: typeof modelData === "object" ? modelData : null
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.alignment: Qt.AlignTop
                    spacing: 6
                    ColumnLayout {
                        Layout.alignment: Qt.AlignHCenter
                        Layout.bottomMargin: 6
                        spacing: 0
                        Label { Layout.alignment: Qt.AlignHCenter; style: Theme.text.labelSm; color: Theme.fgSubtle; text: column.day ? Format.locale.toString(new Date(column.day.date + "T12:00:00"), "ddd") : "" }
                        Label { Layout.alignment: Qt.AlignHCenter; style: Theme.text.subtitle; font.features: { "tnum": 1 }; text: column.day ? Format.locale.toString(new Date(column.day.date + "T12:00:00"), "d") : "" }
                    }
                    Skeleton { visible: !column.day; Layout.fillWidth: true; lines: [100, 100, 100]; barHeight: 30 }
                    Repeater {
                        model: column.day?.slots ?? []
                        delegate: Button {
                            id: slot
                            required property var modelData
                            readonly property var state: BookingKit.core("share.slotState", { picked: root.picked, start: modelData.start, most: root.most })
                            readonly property bool on: state.on
                            readonly property bool full: state.full
                            objectName: "bookingShareSlot"
                            Layout.fillWidth: true
                            implicitHeight: 30
                            variant: "tonal"
                            checked: on
                            enabled: !full
                            text: BookingKit.time(modelData.start)
                            Accessible.role: Accessible.CheckBox
                            Accessible.checked: on
                            tooltip: full ? qsTr("You can share up to 6 times. Remove one first.") : root.range(modelData.start)
                            onClicked: root.toggle(modelData.start)
                        }
                    }
                    Label {
                        visible: !!column.day && column.day.slots.length === 0
                        Layout.alignment: Qt.AlignHCenter
                        Layout.topMargin: 6
                        style: Theme.text.caption
                        color: Theme.fgSubtle
                        text: qsTr("No free times")
                    }
                }
            }
        }
    }
    footer: [
        Label {
            // The count on the left: the footer's row sits on the right, so it takes the rest.
            Layout.preferredWidth: root.cardWidth - 2 * root.footPadding[1] - 16 - cancelButton.implicitWidth - insertButton.implicitWidth
            Layout.leftMargin: 4
            style: Theme.text.caption
            color: Theme.fgMuted
            text: root.picked.length === 0 ? qsTr("Pick up to 6 times. Each one books that time at once.")
                : root.picked.length < root.most ? qsTr("%1 picked. You can pick up to 6.").arg(root.picked.length)
                : qsTr("6 picked. Remove one to pick another.")
        },
        Button { id: cancelButton; objectName: "bookingShareCancel"; variant: "ghost"; size: "sm"; text: qsTr("Cancel"); onClicked: root.reject() },
        Button {
            id: insertButton
            objectName: "bookingShareInsert"
            variant: "primary"
            size: "sm"
            kbd: "Enter"
            enabled: root.picked.length > 0
            text: root.picked.length ? BookingKit.count(root.picked.length, qsTr("Insert 1 time"), qsTr("Insert %1 times")) : qsTr("Insert")
            onClicked: root.submit()
        }
    ]
}
