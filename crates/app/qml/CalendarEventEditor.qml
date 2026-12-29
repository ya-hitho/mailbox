import QtQuick
import QtQuick.Templates as T
import QtQuick.Layouts
import Mailbox
import Mailbox.Ui

CalendarQuickCard {
    id: editor
    objectName: "calendarEventEditor"
    CalendarEditorsCore { id: editorCore }
    bodyHeight: form.implicitHeight
    blockDismissal: saving || (picker.item?.visible ?? false) || startTime.open || endTime.open
    property bool addMeet: false
    // Your own address: on the event already, so never a new guest.
    property string ownAddress
    readonly property bool sameDay: dayText(startValue) === dayText(endValue)
    readonly property bool allDay: occurrence?.allDay ?? false
    onOpened: title.forceActiveFocus(Qt.PopupFocusReason)
    onClosed: {
        if (anchorItem?.visible && anchorItem.occurrence?.key === occurrence?.key)
            anchorItem.forceActiveFocus(Qt.PopupFocusReason)
        anchorItem = null
        anchorPoint = null
    }
    required property var model
    property date startValue
    property date endValue
    readonly property string clockFormat: MailService.nowMs > 0 ? "h:mm AP" : Format.locale.timeFormat(Locale.ShortFormat)
    property var occurrence
    // The calendar\'s color; without one, the account\'s.
    property color markColor: "transparent"
    readonly property var guests: guestField.guests
    property string requestId
    property string failure
    property bool saving
    property bool waiting
    property bool uncertain
    property bool locked: saving || uncertain
    function shiftDay(date,offset) {
        return editorCore.shiftDay(date, offset)
    }
    function dayText(ms) { return Qt.formatDate(new Date(ms),"yyyy-MM-dd") }
    function boundaryText(value) {
        const date = Format.locale.toString(value, "ddd, MMM d, yyyy")
        return editorCore.editorBoundaryMode(!!occurrence?.allDay) === "date"
            ? date : qsTr("%1 · %2").arg(date).arg(Format.locale.toString(value, clockFormat))
    }
    function draftFields() {
        return JSON.parse(editorCore.editorDraftFields(JSON.stringify({
            occurrence, requestId, title: title.text, startMs: startValue.getTime(), endMs: endValue.getTime(),
            guests, address: guestField.text, addMeet, uncertain: uncertain || saving, failure
        })))
    }
    function restoreFields(fields) {
        const p = JSON.parse(editorCore.editorRestoreFields(JSON.stringify(fields ?? {})))
        occurrence = p.occurrence; requestId = p.requestId; title.text = p.title
        startValue = new Date(p.startMs); endValue = new Date(p.endMs)
        guestField.reset(p.guests); guestField.text = p.address; guestField.adding = p.adding
        addMeet = p.addMeet; uncertain = p.uncertain; failure = p.failure
        place(); open()
    }
    function begin(e, anchor = null, point = null) {
        const plan = JSON.parse(editorCore.editorBegin(JSON.stringify(e ?? {})))
        anchorPoint = point
        anchorItem = anchor
        occurrence=e; title.text=plan.title
        startValue = plan.allDay ? new Date(plan.allDayStart + "T12:00:00") : new Date(plan.startMs)
        endValue = plan.allDay ? new Date(plan.allDayEnd + "T12:00:00") : new Date(plan.endMs)
        guestField.reset(plan.guests)
        addMeet=plan.addMeet; failure=plan.failure; saving=plan.saving; waiting=plan.waiting; uncertain=plan.uncertain
        requestId=model.newEventId();place();open()
    }
    function submit() {
        if (saving || !title.text.trim()) return
        if (!guestField.commit()) { guestField.open(); return }
        const startValid = !isNaN(startValue.getTime()), endValid = !isNaN(endValue.getTime())
        const plan = JSON.parse(editorCore.editorSubmitPlan(JSON.stringify({
            saving, title: title.text, occurrence,
            startMs: startValid ? startValue.getTime() : null,
            endMs: endValid ? endValue.getTime() : null,
            startDay: startValid ? dayText(startValue) : "",
            endDay: endValid ? dayText(endValue) : "",
            guests: guestField.emails, addMeet
        })))
        if (plan.action === "fail") { failure = qsTr("Choose an end after the start."); return }
        if (plan.action !== "submit") return
        saving=true; failure=""; model.updateEvent(JSON.stringify(plan.payload), requestId)
    }
    Connections {
        target: editor.model
        ignoreUnknownSignals: true
        function onWriteConsentChanged(id, waiting) { if (id===editor.requestId) editor.waiting=waiting }
        function onEventCreated(id,error,uncertain) {
            const plan = JSON.parse(editorCore.editorEventCreatedPlan(id, editor.requestId, error ?? "", uncertain === true))
            if (!plan.matches) return
            editor.waiting=plan.waiting; editor.saving=plan.saving; editor.failure=plan.failure; editor.uncertain=plan.uncertain
            if (plan.close) editor.close()
        }
    }
    readonly property var schedulePicker: picker.item
    onAboutToHide: if (picker.item?.visible) picker.item.close()
    // The date line, an all-day event's days and an end on another day: the date picker. The date
    // line picks a day only: the event moves there and keeps its times.
    function chooseDate(button, pickingStart, dayOnly) {
        picker.active = true
        picker.item.anchor = button
        picker.item.pickingStart = pickingStart
        picker.item.dayOnly = dayOnly
        picker.item.openAt(pickingStart ? startValue : endValue)
    }
    // The length a new start keeps. An end already before the start has no length to keep: the
    // event's own is used.
    function keptLength() {
        return editorCore.editorKeptLength(!!occurrence?.allDay, startValue.getTime(), endValue.getTime(),
            JSON.stringify(occurrence ?? {}))
    }
    function moveStart(value) {
        const plan = JSON.parse(editorCore.editorMoveStart(JSON.stringify(occurrence ?? {}),
            startValue.getTime(), endValue.getTime(), value.getTime()))
        startValue = value
        endValue = new Date(plan.endMs)
        failure = ""
    }
    function minuteOf(date) { return date.getHours() * 60 + date.getMinutes() }
    // `minute` on the start's day; the event's own instant when it is that minute (its seconds kept,
    // so a turn and a turn back, or Esc on the wheel, change nothing).
    function onStartDay(minute, own) {
        const value = new Date(startValue.getFullYear(), startValue.getMonth(), startValue.getDate(), 0, minute)
        const ownMs = own ? own.getTime() : NaN
        const ownValid = !isNaN(ownMs)
        return new Date(editorCore.editorStartInstant(ownValid, ownValid ? ownMs : 0,
            ownValid ? dayText(ownMs) : "", ownValid ? minuteOf(own) : -1,
            value.getTime(), dayText(value.getTime()), minuteOf(value), minute))
    }
    Loader {
        id: picker
        active: false
        sourceComponent: DateTimePicker {
            objectName: "eventSchedulePicker"
            property bool pickingStart: true
            property bool dayOnly: false
            anchor: startDay
            allowPast: true
            dateOnly: dayOnly || (editor.occurrence?.allDay ?? false)
            confirmText: qsTr("Apply")
            showSendSummary: false
            label: pickingStart ? qsTr("Choose start") : qsTr("Choose end")
            clockFormat: editor.clockFormat
            onAccepted: value => {
                // A new start keeps the event's length, so moving it to another day moves its end too.
                const start = editor.startValue
                if (dayOnly && !editor.allDay)
                    value = new Date(value.getFullYear(), value.getMonth(), value.getDate(), start.getHours(), start.getMinutes(), start.getSeconds(), start.getMilliseconds())
                if (pickingStart) editor.moveStart(value)
                else {
                    editor.endValue = value
                    editor.failure = ""
                }
            }
        }
    }
    component Boundary: T.Button {
        id: control
        enabled: !editor.locked
        property bool isStart
        readonly property date instant: isStart ? editor.startValue : editor.endValue
        Accessible.name: (isStart ? qsTr("Change start, %1") : qsTr("Change end, %1")).arg(editor.boundaryText(instant))
        onClicked: editor.chooseDate(control, isStart, dateHeading)
        hoverEnabled: true
        leftPadding: 0; rightPadding: 0
        leftInset: -2; rightInset: -2
        property bool dateHeading: false
        implicitWidth: Math.ceil(implicitContentWidth) + 2; implicitHeight: Theme.controlMd
        contentItem: Label {
            style: control.dateHeading ? Theme.text.label : Theme.text.control
            // .event-range: tabular digits, so a new time does not move the end and the length.
            font.features: control.dateHeading ? ({}) : { "tnum": 1 }
            text: control.text
            verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
            color: Theme.fg
        }
        background: Rectangle {
            radius: Theme.radiusSm; color: control.hovered ? Theme.surfaceRaisedHover : "transparent"
            FocusRing { visible: control.visualFocus; radius: parent.radius }
        }
    }

    contentItem: Flickable {
        id: scroll
        boundsBehavior: Flickable.StopAtBounds; clip: true
        contentWidth: width; contentHeight: form.implicitHeight + editor.verticalInset * 2
        ColumnLayout {
            id: form
            anchors { left: parent.left; right: parent.right; top: parent.top
                      leftMargin: editor.formInset; rightMargin: editor.formInset; topMargin: editor.verticalInset }
            spacing: 0
            RowLayout {
                Layout.fillWidth: true; spacing: Theme.space2
                Layout.preferredHeight: Theme.controlMd
                AccountMark { tone: editor.occurrence?.tone ?? 1; color: editor.markColor; dotSize: 8 }
                Label {
                    Layout.fillWidth: true; style: Theme.text.control; elide: Text.ElideRight
                    text: [editor.occurrence?.calendar, editor.occurrence?.account]
                            .filter((name, i, names) => name && (i === 0 || name.trim().toLowerCase() !== (names[0] || "").trim().toLowerCase())).join(" · ")
                }
                IconButton {
                    icon.name: "x"; text: qsTr("Close event editor"); kbd: "Esc"; size: "sm"
                    enabled: !editor.saving; onClicked: editor.close()
                }
            }
            CalendarTitleInput {
                id: title; objectName: "editEventTitle"; readOnly: editor.locked
                onAccepted: if (!inputMethodComposing) editor.submit()
            }
            Label {
                visible: !!editor.occurrence && editor.occurrence.recurringInstance !== false
                Layout.fillWidth: true; wrapMode: Text.WordWrap
                style: Theme.text.caption; color: Theme.fgMuted
                text: editor.occurrence?.recurringInstance ? qsTr("Changes apply only to this occurrence.")
                                                          : qsTr("Changes apply only to this event.")
            }
            CalendarFormRow {
                Layout.topMargin: Theme.space2
                iconName: "calendar"
                Boundary {
                    objectName: "editEventDate"; dateHeading: true; isStart: true; Layout.fillWidth: true
                    text: Format.locale.toString(editor.startValue, "dddd, MMMM d, yyyy")
                }
            }
            CalendarFormRow {
                // EventTimeStart, EventTimeEnd: a time opens the wheel over itself. A new start keeps
                // the length; an end on the start's day runs to midnight, each row with its length.
                Boundary {
                    id: startDay; objectName: "editEventStartDay"; isStart: true; visible: editor.allDay
                    text: Format.locale.toString(instant, "MMM d")
                }
                TimeButton {
                    id: startTime; objectName: "editEventStart"; visible: !editor.allDay; enabled: !editor.locked
                    label: qsTr("Start time"); minute: editor.minuteOf(editor.startValue)
                    clock: m => Format.locale.toString(new Date(2000, 0, 1, 0, m), editor.clockFormat)
                    onTurned: m => editor.moveStart(editor.onStartDay(m, new Date(editor.occurrence.startMs)))
                }
                Label { style: Theme.text.control; text: "–"; color: Theme.fgMuted }
                Boundary {
                    id: endDay; objectName: "editEventEndDay"; isStart: false; Layout.maximumWidth: 175
                    visible: editor.allDay || !editor.sameDay
                    text: editor.allDay ? Format.locale.toString(instant, "MMM d")
                        : Format.locale.toString(instant, "MMM d") + " · " + Format.locale.toString(instant, editor.clockFormat)
                }
                TimeButton {
                    id: endTime; objectName: "editEventEnd"; visible: !endDay.visible; enabled: !editor.locked
                    label: qsTr("End time"); minute: editor.minuteOf(editor.endValue)
                    first: startTime.minute + 15; last: 1440; lengthFrom: startTime.minute
                    clock: startTime.clock
                    onTurned: m => { editor.endValue = editor.onStartDay(m, new Date(editor.occurrence.endMs)); editor.failure = "" }
                }
                Label {
                    Layout.fillWidth: true; elide: Text.ElideRight; style: Theme.text.caption; color: Theme.fgMuted
                    font.features: { "tnum": 1 }
                    text: editor.allDay ? qsTr("All day") : editor.endValue > editor.startValue
                          ? Format.eventLength(Math.round((editor.endValue - editor.startValue) / 60000)) : ""
                }
            }
            Rectangle { Layout.fillWidth: true; Layout.topMargin: Theme.space2; Layout.bottomMargin: Theme.space2; implicitHeight: 1; color: Theme.line }
            CalendarFormRow {
                iconName: "mail"
                CalendarGuestInput {
                    id: guestField
                    objectName: "editGuestAddress"
                    readOnly: editor.locked
                    organizerEmails: [editor.ownAddress].filter(Boolean)
                }
            }
            CalendarMeetButton {
                visible: !editor.occurrence?.joinUrl && !editor.occurrence?.meetPending
                added: editor.addMeet
                enabled: !editor.locked
                onClicked: editor.addMeet = !editor.addMeet
            }
            CalendarFormRow {
                visible: !!editor.occurrence?.joinUrl || !!editor.occurrence?.meetPending
                iconName: "check"
                Label {
                    Layout.fillWidth: true; wrapMode: Text.WordWrap
                    style: Theme.text.control; color: Theme.fgMuted
                    text: editor.occurrence?.meetPending ? qsTr("Creating Google Meet link…") : qsTr("%1 meeting attached").arg(editor.occurrence?.meetingProvider || qsTr("Video"))
                }
            }
            RowLayout {
                visible: editor.waiting; Layout.fillWidth: true
                Label { Layout.fillWidth: true; text: qsTr("Waiting for Google…"); color: Theme.fgMuted }
                Button { size: "sm"; variant: "ghost"; text: qsTr("Cancel sign-in"); onClicked: editor.model.cancelConsent() }
            }
            Label { visible: !!text; text: editor.failure || guestField.error; Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.danger }
            Rectangle { Layout.fillWidth: true; Layout.topMargin: Theme.space2; implicitHeight: 1; color: Theme.line }
            RowLayout {
                Layout.fillWidth: true; Layout.topMargin: Theme.space3
                Item { Layout.fillWidth: true }
                Button {
                    objectName: "saveEditedEvent"; variant: "primary"
                    text: editor.uncertain ? qsTr("Retry save") : editor.guests.some(g => !g.organizer) || editor.occurrence?.guests?.some(g => g.status !== "organizer") || guestField.pending ? qsTr("Save & send updates") : qsTr("Save")
                    enabled: !!title.text.trim() && !editor.saving
                    loading: editor.saving; loadingLabel: qsTr("Saving…"); onClicked: editor.submit()
                }
            }
        }
        WheelScroller { flickable: scroll; enabled: scroll.contentHeight > scroll.height }
    }
}
